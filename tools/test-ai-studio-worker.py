"""Offline regression for AI Studio's one-shot worker. Run with Python 3."""
import json
from pathlib import Path
import subprocess
import sys
import unittest

WORKER = Path(__file__).with_name("ai-studio-worker.py")
ENTRY = 'if __name__ == "__main__":'
FIXTURE = r'''
import time

real_deadline = with_deadline

def with_deadline(action, seconds):
    expected = {"probe": 12, "chat": 115, "remote": 115}
    if seconds not in expected.values():
        raise AssertionError("Unexpected production deadline")
    return real_deadline(action, 0.1)

def reset_network(url, data=None, token=None, timeout=100):
    if token is not None:
        raise AssertionError("No fixture should send a token")
    if url == OLLAMA + "/api/tags":
        return {"models": [{"name": "fixture"}]}
    if url != OLLAMA + "/api/chat":
        raise AssertionError("Unexpected fixture URL")
    prompt = data["messages"][-1]["content"]
    if prompt == "slow":
        time.sleep(20)
    if prompt == "failure":
        raise OSError("fixture failure")
    return {"done": True, "message": {"content": "fixture reply"}}

request = reset_network
discover = lambda: None
local_gpu = lambda config: contextlib.nullcontext()
ensure_idle = lambda: None

def sprong_motion(config):
    return {"text": "motion route fixture"}
'''


class WorkerDeadline(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = WORKER.read_text(encoding="utf-8")
        if source.count(ENTRY) != 1:
            raise AssertionError("Expected one worker entry point")
        cls.source = source.replace(ENTRY, FIXTURE + "\n" + ENTRY, 1)

    def call_worker(self, payload):
        child = subprocess.run(
            [sys.executable, "-I", "-B", "-c", self.source],
            input=json.dumps(payload),
            capture_output=True,
            text=True,
            timeout=8,
            check=True,
        )
        self.assertEqual(child.stderr, "")
        return json.loads(child.stdout)

    def chat(self, prompt, op="chat"):
        return self.call_worker({
            "op": op, "model": "fixture",
            "messages": [{"role": "user", "content": prompt}],
        })

    def test_probe(self):
        self.assertEqual(self.call_worker({"op": "probe"})["models"], ["fixture"])

    def test_chat(self):
        self.assertEqual(self.chat("quick"), {"text": "fixture reply"})

    def test_deadline_and_retry(self):
        slow = self.chat("slow")
        self.assertIn("exceeded its time limit", slow["error"])
        self.assertNotIn("text", slow)
        self.assertEqual(self.chat("retry"), {"text": "fixture reply"})

    def test_error_stays_structured(self):
        self.assertIn("Provider unavailable", self.chat("failure")["error"])

    def test_remote_requires_confirmation(self):
        self.assertIn("Confirm sending", self.chat("remote", "remote")["error"])

    def test_motion_bypasses_text_deadline(self):
        self.assertEqual(self.call_worker({"op": "sprong"}), {"text": "motion route fixture"})


if __name__ == "__main__":
    unittest.main(verbosity=2)
