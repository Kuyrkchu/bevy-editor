"""Private, one-request AI Studio adapter. Reads JSON on stdin; never runs model output."""
import contextlib
import json
import os
from pathlib import Path
import queue
import re
import subprocess
import sys
import tempfile
import threading
import urllib.request
import urllib.error

MAX_REPLY = 2 * 1024 * 1024
MAX_RESULT = 64 * 1024 * 1024
OLLAMA = "http://127.0.0.1:11434"
REMOTE = "https://api.openai.com/v1/chat/completions"
MODEL = re.compile(r"[A-Za-z0-9][A-Za-z0-9._:/-]{0,119}\Z")
JOB = re.compile(r"ai-(triposr|kimodo)-[a-z0-9_]{5,32}\Z")


class RefuseRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def request(url, data=None, token=None, timeout=100):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(
        url, None if data is None else json.dumps(data).encode(), headers
    )
    opener = urllib.request.build_opener(
        urllib.request.ProxyHandler({}), RefuseRedirect()
    )
    try:
        with opener.open(req, timeout=timeout) as response:
            result = response.read(MAX_REPLY + 1)
    except urllib.error.HTTPError as error:
        raise ValueError(f"HTTP {error.code}; check model, provider or access.") from None
    if len(result) > MAX_REPLY:
        raise ValueError("Provider response is too large.")
    return json.loads(result)


def bridge_root(text):
    p = Path(text).expanduser()
    if not text or not p.is_absolute() or not (p / "ai_jobs.py").is_file():
        raise ValueError("Select the installed Skyward Asset Bridge directory.")
    return p.resolve(strict=True)


def discover():
    home = Path.home()
    candidates = [
        os.environ.get("RILL_AI_BRIDGE"),
        home / "Проекты" / "Skyward-Asset-Bridge",
        home / "Projects" / "Skyward-Asset-Bridge",
        home / "Skyward-Asset-Bridge",
    ]
    for p in candidates:
        try:
            if p:
                return bridge_root(str(p))
        except (ValueError, OSError):
            pass
    return None


def status(cfg):
    local = []
    notice = ""
    root = bridge_root(cfg["bridge"]) if cfg.get("bridge") else discover()
    try:
        models = request(OLLAMA + "/api/tags", timeout=4).get("models", [])
        local = [x["name"] for x in models if MODEL.fullmatch(x.get("name", ""))][:50]
    except (OSError, ValueError, KeyError):
        notice = "Ollama not reachable on 127.0.0.1:11434."
    tools = []
    if root:
        base = root.parent
        if (base / "Local-AI-3D" / "run-local.sh").is_file():
            tools.append("TripoSR: runner found")
        if (base / "Local-AI-Motion" / "kimodo-local").is_file():
            cache = base / "Local-AI-Motion" / ".runtime" / "hf-hub"
            needed = {
                "models--meta-llama--Meta-Llama-3-8B-Instruct": "config.json",
                "models--McGill-NLP--LLM2Vec-Meta-Llama-3-8B-Instruct-mntp": "adapter_config.json",
                "models--McGill-NLP--LLM2Vec-Meta-Llama-3-8B-Instruct-mntp-supervised": "adapter_config.json",
            }
            ready = all(any((cache / repo / "snapshots").glob("*/" + marker))
                        for repo, marker in needed.items())
            tools.append("Kimodo: encoder found" if ready else "Kimodo: encoder missing")
        if sprong_runner(root).is_file():
            tools.append("SprongMotion: CPU runner found")
        if (root / "sculta-roundtrip.mjs").is_file():
            tools.append("Sculta / Blender: bridge found")
    return {
        "bridge": str(root) if root else None,
        "models": local, "tools": tools, "text": notice
    }


@contextlib.contextmanager
def local_gpu(cfg):
    root = bridge_root(cfg["bridge"]) if cfg.get("bridge") else discover()
    # Match the Linux Bridge's GPU queue. No second GPU worker while it owns the lock.
    if root and os.name == "posix":
        import fcntl
        output = root / "output"
        if output.is_symlink():
            raise ValueError("Unsafe Bridge output directory.")
        output.mkdir(exist_ok=True, mode=0o700)
        fd = os.open(output / ".ai-job.lock",
                     os.O_WRONLY | os.O_CREAT | os.O_NOFOLLOW, 0o600)
        with os.fdopen(fd, "w") as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise ValueError("Bridge is using the GPU. Wait, then retry.") from None
            yield
    else:
        yield


def ensure_idle():
    # A model loaded outside this workflow is not ours to unload.
    models = request(OLLAMA + "/api/ps", timeout=4).get("models", [])
    if models:
        raise ValueError("Ollama already has a model loaded. Stop it, then retry.")


def chat(cfg, remote=False):
    model = cfg.get("model", "")
    if not MODEL.fullmatch(model):
        raise ValueError("Enter a valid model name.")
    messages = cfg.get("messages", [])
    if not 1 <= len(messages) <= 13 or messages[-1].get("role") != "user":
        raise ValueError("Invalid chat turn.")
    for turn in messages:
        if turn.get("role") not in {"user", "assistant"} or not isinstance(turn.get("content"), str):
            raise ValueError("Invalid message.")
        if not 1 <= len(turn["content"]) <= 4096:
            raise ValueError("Message is too long.")
    if remote:
        if cfg.get("approved_remote") is not True:
            raise ValueError("Confirm sending this chat to the remote provider.")
        token = os.environ.get("RILL_AI_REMOTE_TOKEN", "")
        if not token or len(token) > 1024 or any(ord(c) < 33 or ord(c) > 126 for c in token):
            raise ValueError("Set RILL_AI_REMOTE_TOKEN outside the editor.")
        data = {"model": model, "messages": messages, "max_completion_tokens": 512, "stream": False}
        r = request(REMOTE, data, token=token)
        answer = r["choices"][0]["message"]["content"]
    else:
        with local_gpu(cfg):
            ensure_idle()
            # Some compatible local models do not support disabling reasoning.
            data = {"model": model, "messages": messages, "stream": False,
                    "keep_alive": 0, "options": {"num_ctx": 4096, "num_predict": 768}}
            if model.startswith(("gemma4", "ornith")):
                data["think"] = False
            r = request(OLLAMA + "/api/chat", data)
            if r.get("done") is not True:
                raise ValueError("Incomplete Ollama response.")
            answer = r["message"]["content"]
    if not isinstance(answer, str) or not answer.strip():
        raise ValueError("No visible answer returned by the model.")
    return {"text": answer.strip()[:4096]}


def leaf(path, suffixes, max_size=MAX_RESULT):
    if path.is_symlink() or not path.is_file() or path.suffix.lower() not in suffixes:
        raise ValueError("Choose a supported regular file, not a symlink.")
    if not 0 < path.stat().st_size <= max_size:
        raise ValueError("File is empty or too large.")
    return path.resolve(strict=True)


def generate(cfg, model):
    if cfg.get("trusted_bridge") is not True:
        raise ValueError("Confirm that you trust this installed Bridge.")
    root = bridge_root(cfg["bridge"])
    # The Bridge itself takes the exclusive job lock, checks model readiness,
    # opens local inputs, and starts only the selected preinstalled runner.
    # Require Ollama to be responsive and idle when switching to GPU work.
    ensure_idle()
    x = cfg.get("source", "").strip()
    if model == "triposr":
        path = Path(x).expanduser()
        if not path.is_absolute():
            raise ValueError("Select an absolute path to the input image.")
        x = str(leaf(path, {".png", ".jpg", ".jpeg", ".webp"}, 24 * 1024 * 1024))
    elif not 1 <= len(x) <= 4000:
        raise ValueError("Enter a short animation brief.")
    child = subprocess.run(
        [sys.executable, "-B", str(root / "ai_jobs.py"), model, "--", x],
        stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8",
        errors="replace", timeout=1860 if model == "kimodo" else 960, check=False,
        cwd=root,
    )
    lines = child.stdout.splitlines()
    if not lines:
        raise ValueError("Bridge did not produce a result manifest.")
    m = Path(lines[0])
    output = root / "output"
    if (output.is_symlink() or m.name != "manifest.json" or
        not JOB.fullmatch(m.parent.name) or m.parent.parent != output or
        m.parent.is_symlink() or m.is_symlink() or not m.is_file() or
        m.stat().st_size > 32_000):
        raise ValueError("Unexpected Bridge result path.")
    result = json.loads(m.read_text(encoding="utf-8"))
    if (result.get("schema") != 1 or result.get("job_id") != m.parent.name or
        result.get("model") != model or result.get("share_in_chat") is not False):
        raise ValueError("Unexpected Bridge result.")
    if child.returncode != 0 or result.get("status") != "complete":
        raise ValueError(str(result.get("message", "Generation did not complete."))[:350])
    suffixes = {".glb"} if model == "triposr" else {".bvh"}
    for a in result.get("artifacts", [])[:8]:
        rel = Path(a["path"])
        if rel.is_absolute() or ".." in rel.parts or rel.suffix.lower() not in suffixes:
            continue
        p = m.parent / rel
        if p.resolve(strict=True) != p:
            continue
        return {"artifact": str(leaf(p, suffixes)), "text": "Result staged. Nothing imported yet."}
    raise ValueError("Bridge output did not contain a valid artifact.")


def convert_sculta(cfg):
    if cfg.get("trusted_bridge") is not True:
        raise ValueError("Confirm that you trust this installed Bridge.")
    root = bridge_root(cfg["bridge"])
    path = Path(cfg.get("source", "").strip()).expanduser()
    if not path.is_absolute():
        raise ValueError("Select an absolute path to the .sculta file.")
    source = leaf(path, {".sculta"}, 1024 * 1024)
    output = root / "output"
    if output.is_symlink() or (root / "bridge.py").is_symlink():
        raise ValueError("Unsafe Bridge path.")
    child = subprocess.run(
        [sys.executable, "-B", str(root / "bridge.py"), "sculta", str(source)],
        stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8",
        errors="replace", timeout=150, cwd=root, check=False,
    )
    out = child.stdout.splitlines()
    if child.returncode != 0 or len(out) != 1:
        raise ValueError("Sculta / Blender conversion failed; inspect the local Bridge.")
    blend = Path(out[0])
    if (blend.parent.parent != output or
        not re.fullmatch(r"sculta-[a-z0-9_]{5,32}", blend.parent.name) or
        blend.parent.is_symlink() or blend.name != "model.blend"):
        raise ValueError("Unexpected Sculta output path.")
    model = leaf(blend.with_name("model.glb"), {".glb"})
    return {"artifact": str(model), "text": "Result staged. Nothing imported yet."}

def sprong_runner(root):
    name = "sprong-local.exe" if os.name == "nt" else "sprong-local"
    return root.parent / "Local-AI-Motion" / "SprongMotion-14M" / name


def sprong_motion(cfg):
    if cfg.get("trusted_bridge") is not True:
        raise ValueError("Confirm that you trust this installed Bridge.")
    root = bridge_root(cfg["bridge"])
    runner = sprong_runner(root)
    if runner.is_symlink() or not runner.is_file():
        raise ValueError("SprongMotion local CPU runtime is not installed.")
    prompt = cfg.get("source", "").strip()
    if not 1 <= len(prompt) <= 1000:
        raise ValueError("Enter a short English motion prompt (up to 1000 characters).")
    output = root / "output"
    if output.is_symlink():
        raise ValueError("Unsafe Bridge output directory.")
    output.mkdir(exist_ok=True, mode=0o700)
    job = Path(tempfile.mkdtemp(prefix="sprong-", dir=output))
    bvh = job / "motion.bvh"
    run = subprocess.run([str(runner), prompt, str(bvh)], stdin=subprocess.DEVNULL,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         timeout=30, cwd=job, check=False)
    if run.returncode != 0:
        raise ValueError("SprongMotion could not finish this clip.")
    artifact = leaf(bvh, {".bvh"})
    return {"artifact": str(artifact), "text": "CPU motion ready; retarget in Blender."}

def with_deadline(action, seconds):
    """Bound elapsed time in the one-shot adapter, independently of socket timeouts."""
    outcome = queue.Queue(maxsize=1)

    def perform():
        try:
            outcome.put((True, action()))
        except Exception as exc:
            outcome.put((False, exc))

    # Only network/probe operations use this helper. On timeout the one-shot
    # adapter returns an error and exits; no model subprocess is left behind.
    threading.Thread(target=perform, daemon=True).start()
    try:
        ok, value = outcome.get(timeout=seconds)
    except queue.Empty:
        raise ValueError("AI request exceeded its time limit. Try again.") from None
    if not ok:
        raise value
    return value


def main():
    raw = sys.stdin.buffer.read(64 * 1024 + 1)
    if len(raw) > 64 * 1024:
        raise ValueError("Request too large.")
    cfg = json.loads(raw)
    op = cfg["op"]
    if op == "probe":
        return with_deadline(lambda: status(cfg), 12)
    if op in {"chat", "remote"}:
        return with_deadline(lambda: chat(cfg, op == "remote"), 115)
    if op == "sprong":
        return sprong_motion(cfg)
    if op == "sculta":
        return convert_sculta(cfg)
    if op in {"triposr", "kimodo"}:
        return generate(cfg, op)
    raise ValueError("Unsupported action.")


if __name__ == "__main__":
    try:
        result = main()
    except ValueError as exc:
        result = {"error": str(exc)[:420]}
    except (OSError, KeyError, TypeError, subprocess.SubprocessError):
        result = {"error": "Provider unavailable, invalid response or request timeout."}
    print(json.dumps(result, ensure_ascii=True))
