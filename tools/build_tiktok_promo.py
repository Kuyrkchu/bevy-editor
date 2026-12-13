#!/usr/bin/env python3
"""Render an original, cinematic 9:16 Bevy Editor promo using real repository screenshots."""
from __future__ import annotations
import argparse
import math
import os
import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops

ROOT = Path(__file__).resolve().parents[1]
W, H, FPS = 1080, 1920, 30
SCENE_SECONDS = 4.4
TRANSITION_SECONDS = 0.4
FRAMES_PER_SCENE = round(SCENE_SECONDS * FPS)
TRANSITION_FRAMES = round(TRANSITION_SECONDS * FPS)
TOTAL_FRAMES = FRAMES_PER_SCENE * 7 - TRANSITION_FRAMES * 6
DURATION = TOTAL_FRAMES / FPS

NAVY = (7, 10, 19)
BLUE = (75, 151, 255)
CYAN = (91, 231, 220)
VIOLET = (153, 125, 255)
WHITE = (244, 248, 255)
MUTED = (158, 174, 197)
FONT_DIR = Path("/usr/share/fonts/truetype/dejavu")
FONT_BOLD = FONT_DIR / "DejaVuSans-Bold.ttf"
FONT_REG = FONT_DIR / "DejaVuSans.ttf"

def font(size: int, bold: bool = False):
    path = FONT_BOLD if bold else FONT_REG
    if not path.exists():
        return ImageFont.load_default()
    return ImageFont.truetype(str(path), size)

def ease(x: float) -> float:
    x = max(0.0, min(1.0, x))
    return x * x * (3.0 - 2.0 * x)

def draw_center(draw, text, y, fnt, fill, max_width=970, spacing=14):
    lines = text.split("\n")
    heights = []
    for line in lines:
        box = draw.textbbox((0, 0), line, font=fnt)
        heights.append(box[3] - box[1])
    total = sum(heights) + spacing * (len(lines) - 1)
    yy = y - total / 2
    for line, height in zip(lines, heights):
        box = draw.textbbox((0, 0), line, font=fnt)
        tw = box[2] - box[0]
        if tw > max_width:
            # Reduce font size just enough to keep the line inside the safe area.
            scale = max_width / tw
            smaller = font(max(28, int(fnt.size * scale)), bold=True)
            box = draw.textbbox((0, 0), line, font=smaller)
            tw = box[2] - box[0]
            use_font = smaller
        else:
            use_font = fnt
        draw.text(((W - tw) / 2, yy - box[1]), line, font=use_font, fill=fill)
        yy += height + spacing

def load_logo():
    path = ROOT / "icons" / "Bevy.png"
    logo = Image.open(path).convert("RGBA")
    alpha = logo.getchannel("A")
    if alpha.getextrema() == (255, 255):
        gray = logo.convert("L")
        alpha = ImageChops.invert(gray).point(lambda p: int(p * 0.9))
    tint = Image.new("RGBA", logo.size, (235, 246, 255, 0))
    tint.putalpha(alpha)
    bbox = tint.getbbox()
    return tint.crop(bbox) if bbox else tint

def background(accent, seed):
    yy, xx = np.mgrid[0:H, 0:W]
    base = np.zeros((H, W, 3), dtype=np.uint8)
    base[:, :, 0] = NAVY[0]
    base[:, :, 1] = NAVY[1]
    base[:, :, 2] = NAVY[2]
    for cx, cy, radius, strength in [
        (W * 0.78, H * 0.18, 760, 0.24),
        (W * 0.15, H * 0.67, 700, 0.16),
        (W * 0.52, H * 0.96, 600, 0.10),
    ]:
        dist = np.sqrt(((xx - cx) / radius) ** 2 + ((yy - cy) / radius) ** 2)
        glow = np.clip(1 - dist, 0, 1) ** 2 * strength
        for channel in range(3):
            base[:, :, channel] = np.clip(
                base[:, :, channel] + glow * accent[channel] * 1.8, 0, 255
            )
    im = Image.fromarray(base, "RGB").convert("RGBA")
    grid = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    gd = ImageDraw.Draw(grid)
    for x in range(0, W, 72):
        gd.line((x, 0, x, H), fill=(99, 150, 210, 14), width=1)
    for y in range(0, H, 72):
        gd.line((0, y, W, y), fill=(99, 150, 210, 14), width=1)
    im = Image.alpha_composite(im, grid)
    # Large, soft orbital rings make the opening and transitions feel cinematic.
    rings = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    rd = ImageDraw.Draw(rings)
    cx, cy = W // 2, int(H * 0.49)
    for i in range(5):
        r = 220 + i * 74
        rd.ellipse((cx-r, cy-r, cx+r, cy+r), outline=(*accent, max(10, 35-i*4)), width=2)
    rings = rings.filter(ImageFilter.GaussianBlur(1.2))
    im = Image.alpha_composite(im, rings)
    # Static star field with deterministic placement per scene.
    rng = np.random.default_rng(seed)
    stars = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sd = ImageDraw.Draw(stars)
    for _ in range(85):
        x = int(rng.integers(25, W-25))
        y = int(rng.integers(25, H-25))
        r = int(rng.choice([1, 1, 2, 2, 3]))
        a = int(rng.integers(35, 115))
        sd.ellipse((x-r, y-r, x+r, y+r), fill=(174, 211, 255, a))
    return Image.alpha_composite(im, stars)

def add_brand(draw, logo, version=True):
    mark = logo.copy()
    mark.thumbnail((58, 58), Image.Resampling.LANCZOS)
    # Use the actual Bevy mark from icons/Bevy.png; no substitute monogram.
    draw._brand_logo = mark
    draw.text((132, 72), "BEVY EDITOR", font=font(25, True), fill=WHITE)
    draw.text((134, 108), "BUILT WITH BEVY ENGINE", font=font(12, True), fill=(137, 183, 226))
    if version:
        draw.rounded_rectangle((850, 76, 1026, 124), radius=22,
                               fill=(15, 27, 45, 230), outline=(79, 131, 190, 130), width=2)
        draw.text((938, 100), "v0.11.3  /  ALPHA", font=font(13, True),
                  fill=(189, 213, 242), anchor="mm")

def screenshot_card(screen: Image.Image, accent):
    card_w, card_h = 972, 630
    screen = screen.convert("RGB")
    screen.thumbnail((card_w-22, card_h-22), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", (card_w, card_h), (12, 19, 31, 255))
    # A thin editor-like chrome frame around the actual screenshot, not a fake UI.
    d = ImageDraw.Draw(canvas)
    d.rounded_rectangle((0, 0, card_w-1, card_h-1), radius=22,
                        fill=(12, 19, 31, 255), outline=(*accent, 180), width=2)
    x = (card_w - screen.width) // 2
    y = (card_h - screen.height) // 2
    mask = Image.new("L", screen.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, screen.width-1, screen.height-1), radius=12, fill=255)
    canvas.alpha_composite(Image.composite(screen, Image.new("RGB", screen.size, (12,19,31)), mask).convert("RGBA"), (x, y))
    # A tiny moving-light strip is added by the per-frame pass.
    return canvas

def make_scene(kind, kicker, title, subtitle, screen_path, accent, logo):
    im = background(accent, len(kind) * 11 + len(title))
    # Soft glow behind the screenshot card.
    glow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((60, 560, 1020, 1480), fill=(*accent, 48))
    glow = glow.filter(ImageFilter.GaussianBlur(105))
    im = Image.alpha_composite(im, glow)
    d = ImageDraw.Draw(im)
    mark = logo.copy()
    mark.thumbnail((58, 58), Image.Resampling.LANCZOS)
    im.alpha_composite(mark, (58, 72))
    add_brand(d, logo)
    d = ImageDraw.Draw(im)
    d.text((W//2, 218), kicker.upper(), font=font(17, True), fill=accent, anchor="mm")
    draw_center(d, title, 365, font(69, True), WHITE, 980, 10)
    d.text((W//2, 505), subtitle, font=font(25), fill=MUTED, anchor="mm")
    screen = Image.open(ROOT / screen_path).convert("RGB")
    card = screenshot_card(screen, accent)
    # Shadow, then the real screenshot inside the card.
    shadow = Image.new("RGBA", (card.width+70, card.height+70), (0,0,0,0))
    sd = ImageDraw.Draw(shadow)
    sd.rounded_rectangle((30, 30, card.width+40, card.height+40), radius=34, fill=(0,0,0,190))
    shadow = shadow.filter(ImageFilter.GaussianBlur(34))
    x, y = (W-card.width)//2, 670
    im.alpha_composite(shadow, (x-35, y-15))
    # Slight tilt and perspective-like motion from the camera pass.
    card = card.rotate(0.8, resample=Image.Resampling.BICUBIC, expand=False)
    im.alpha_composite(card, (x, y))
    d = ImageDraw.Draw(im)
    # Feature chips, styled like motion-graphics lower thirds.
    labels = ["2D / 3D", "RUST", "OPEN SOURCE"]
    widths = [154, 126, 216]
    start = (W - sum(widths) - 24*2) // 2
    for label, width in zip(labels, widths):
        d.rounded_rectangle((start, 1370, start+width, 1428), radius=29,
                            fill=(13, 26, 44, 225), outline=(*accent, 145), width=2)
        d.text((start+width//2, 1399), label, font=font(16, True), fill=WHITE, anchor="mm")
        start += width + 24
    d.line((72, 1510, W-72, 1510), fill=(75, 109, 151, 120), width=2)
    d.text((72, 1540), "BEVY EDITOR  /  EARLY ALPHA PREVIEW", font=font(14, True), fill=(132, 155, 184))
    d.text((W-72, 1540), "RUST  •  BEVY  •  ECS", font=font(14, True), fill=(132, 155, 184), anchor="ra")
    return im

def make_intro(logo):
    im = background(VIOLET, 101)
    d = ImageDraw.Draw(im)
    # Large, real Bevy mark with an aura.
    halo = Image.new("RGBA", (W, H), (0,0,0,0))
    hd = ImageDraw.Draw(halo)
    hd.ellipse((240, 450, 840, 1050), fill=(*CYAN, 55))
    halo = halo.filter(ImageFilter.GaussianBlur(110))
    im = Image.alpha_composite(im, halo)
    d = ImageDraw.Draw(im)
    cx, cy = W//2, 700
    for i in range(7):
        r = 160 + i*55
        d.ellipse((cx-r, cy-r, cx+r, cy+r), outline=(102, 182, 255, max(12, 68-i*7)), width=2)
    mark = logo.copy()
    mark.thumbnail((330, 330), Image.Resampling.LANCZOS)
    im.alpha_composite(mark, (cx-mark.width//2, cy-mark.height//2))
    d = ImageDraw.Draw(im)
    d.text((cx, 1080), "BEVY ENGINE", font=font(78, True), fill=WHITE, anchor="mm")
    d.text((cx, 1195), "BEVY EDITOR", font=font(44, True), fill=CYAN, anchor="mm")
    d.text((cx, 1280), "BUILD WORLDS WITH RUST", font=font(24, True), fill=MUTED, anchor="mm")
    d.rounded_rectangle((260, 1400, 820, 1468), radius=34,
                        fill=(14, 30, 50, 230), outline=(91, 178, 224, 155), width=2)
    d.text((540, 1434), "RUST  •  ECS  •  OPEN SOURCE", font=font(18, True), fill=WHITE, anchor="mm")
    d.text((540, 1660), "INDEPENDENT COMMUNITY PROJECT", font=font(15, True),
           fill=(115, 145, 180), anchor="mm")
    return im

def make_outro(logo):
    im = background(BLUE, 202)
    d = ImageDraw.Draw(im)
    mark = logo.copy()
    mark.thumbnail((220, 220), Image.Resampling.LANCZOS)
    halo = Image.new("RGBA", (W, H), (0,0,0,0))
    hd = ImageDraw.Draw(halo)
    hd.ellipse((320, 260, 760, 700), fill=(*BLUE, 55))
    halo = halo.filter(ImageFilter.GaussianBlur(90))
    im = Image.alpha_composite(im, halo)
    im.alpha_composite(mark, (W//2-mark.width//2, 380))
    d = ImageDraw.Draw(im)
    d.text((W//2, 760), "BEVY EDITOR", font=font(76, True), fill=WHITE, anchor="mm")
    d.text((W//2, 865), "0.11.3  /  EARLY ALPHA", font=font(26, True), fill=CYAN, anchor="mm")
    d.text((W//2, 1020), "BUILD WORLDS WITH RUST", font=font(30, True), fill=WHITE, anchor="mm")
    d.rounded_rectangle((170, 1160, 910, 1260), radius=30,
                        fill=(27, 65, 103, 210), outline=(112, 190, 255, 190), width=2)
    d.text((540, 1210), "EXPLORE THE PROJECT  ↗", font=font(27, True), fill=WHITE, anchor="mm")
    d.text((W//2, 1360), "GITHUB.COM / KUYRKCHU / BEVY-EDITOR",
           font=font(17, True), fill=(154, 183, 215), anchor="mm")
    d.text((W//2, 1530), "WINDOWS  •  LINUX  •  OPEN SOURCE",
           font=font(17, True), fill=MUTED, anchor="mm")
    return im

def camera_frame(scene: Image.Image, local_frame: int, seed: int):
    p = local_frame / max(1, FRAMES_PER_SCENE-1)
    # Slow push-in with a gentle lateral drift, like a motion-graphics camera.
    zoom = 1.0 + 0.055 * ease(p)
    nw, nh = int(W*zoom), int(H*zoom)
    enlarged = scene.resize((nw, nh), Image.Resampling.LANCZOS)
    drift_x = int(math.sin(p*math.pi*1.25 + seed) * 12)
    drift_y = int(math.cos(p*math.pi + seed*.4) * 9)
    left = (nw-W)//2 + drift_x
    top = (nh-H)//2 + drift_y
    frame = enlarged.crop((left, top, left+W, top+H)).convert("RGBA")
    # Moving diagonal light streak; restrained so the real UI remains readable.
    sweep_x = int(-380 + p * (W+760))
    streak = Image.new("RGBA", (W, H), (0,0,0,0))
    sd = ImageDraw.Draw(streak)
    sd.polygon([(sweep_x-90, 0), (sweep_x+10, 0), (sweep_x-430, H), (sweep_x-530, H)],
               fill=(*CYAN, 19))
    streak = streak.filter(ImageFilter.GaussianBlur(30))
    frame = Image.alpha_composite(frame, streak)
    # A few drifting particles add depth without obscuring the screenshots.
    pd = ImageDraw.Draw(frame)
    for i in range(16):
        x = int((i*173 + local_frame*2.7 + seed*61) % W)
        y = int((i*251 - local_frame*3.1 + seed*93) % H)
        r = 2 if i % 3 else 3
        pd.ellipse((x-r, y-r, x+r, y+r), fill=(150, 218, 255, 70))
    return frame.convert("RGB")

def synth_audio(path: Path):
    sr = 48000
    n = int(DURATION * sr)
    t = np.arange(n, dtype=np.float64) / sr
    bpm = 126.0
    beat = 60.0 / bpm
    phase = (t % beat) / beat
    audio = np.zeros(n, dtype=np.float64)
    # Warm, original synth pad (no third-party music).
    chord_roots = [110.0, 130.81, 146.83, 98.0]
    chord_idx = (np.floor(t / (beat*4)).astype(int) % len(chord_roots))
    root = np.take(np.array(chord_roots), chord_idx)
    pad = (np.sin(2*np.pi*root*t) +
           .48*np.sin(2*np.pi*root*1.5*t + .4) +
           .28*np.sin(2*np.pi*root*2*t + 1.2))
    pad *= .075 * (0.65 + .35*np.sin(2*np.pi*t/8.8))
    audio += pad
    # Deep bass pulse.
    bass_env = np.exp(-phase*7.0)
    audio += .19*np.sin(2*np.pi*(root/2)*t) * bass_env
    # Four-on-the-floor kick and bright clap/hat accents.
    beat_index = np.floor(t / beat)
    beat_phase = (t / beat) - beat_index
    kick_env = np.exp(-beat_phase*24)
    kick_freq = 48 + 28*np.exp(-beat_phase*10)
    audio += .30*np.sin(2*np.pi*kick_freq*t) * kick_env * (beat_index % 1 == 0)
    noise = np.random.default_rng(42).normal(0, 1, n)
    snare_phase = (t % (beat*2)) / (beat*2)
    snare_env = np.exp(-snare_phase*42)
    snare_gate = ((np.floor(t/(beat*2)) % 1) == 0)
    audio += .045*noise*snare_env*snare_gate
    hat_phase = (t % (beat/2)) / (beat/2)
    hat_env = np.exp(-hat_phase*70)
    audio += .018*noise*hat_env
    # Risers at the start of each new editor section.
    for sec in np.arange(SCENE_SECONDS-TRANSITION_SECONDS, DURATION, SCENE_SECONDS-TRANSITION_SECONDS):
        q = np.clip((t-(sec-.65))/.65, 0, 1)
        riser = np.sin(2*np.pi*(220+900*q)*t) * (q**2) * (t < sec)
        audio += .035*riser
    # Fade in/out and soft limiting.
    fade = np.minimum(1, t/1.1) * np.minimum(1, (DURATION-t)/1.3)
    audio = np.tanh(audio*1.45) * fade * .88
    stereo = np.stack([audio, np.roll(audio, 137)], axis=1)
    pcm = np.int16(np.clip(stereo, -1, 1) * 32767)
    with wave.open(str(path), "wb") as wav:
        wav.setnchannels(2)
        wav.setsampwidth(2)
        wav.setframerate(sr)
        wav.writeframes(pcm.tobytes())

def write_srt(path: Path):
    entries = [
        (0.0, 4.4, "BEVY ENGINE — BEVY EDITOR\nBuild worlds with Rust"),
        (4.0, 8.4, "Твоя точка старта — Project Launcher"),
        (8.0, 12.4, "Проекты, избранное и быстрый поиск"),
        (12.0, 16.4, "Сцены 2D и 3D. Иерархия и инспектор."),
        (16.0, 20.4, "Forma — моделирование и геометрия."),
        (20.0, 24.4, "Rust tooling: rust-analyzer, Cargo и ECS."),
        (24.0, DURATION, "Bevy Editor 0.11.3 — ранняя alpha.\nOpen source · Windows · Linux"),
    ]
    def stamp(value):
        ms = int(value*1000)
        h, ms = divmod(ms, 3600000)
        m, ms = divmod(ms, 60000)
        s, ms = divmod(ms, 1000)
        return f"{h:02}:{m:02}:{s:02},{ms:03}"
    with path.open("w", encoding="utf-8") as f:
        for i, (start, end, text) in enumerate(entries, 1):
            f.write(f"{i}\n{stamp(start)} --> {stamp(end)}\n{text}\n\n")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output-dir", default="dist")
    args = parser.parse_args()
    outdir = Path(args.output_dir)
    outdir.mkdir(parents=True, exist_ok=True)
    required = [
        "icons/Bevy.png",
        "docs/screenshots/Launcher.png",
        "docs/screenshots/ProjectList.png",
        "docs/screenshots/BevyScene.png",
        "docs/screenshots/BevyForma.png",
        "docs/screenshots/BevyScript.png",
    ]
    for item in required:
        if not (ROOT/item).is_file():
            raise FileNotFoundError(f"Required real project asset is missing: {item}")
    logo = load_logo()
    scenes = [
        make_intro(logo),
        make_scene("launcher", "01 / PROJECT LAUNCHER", "ТВОЯ ТОЧКА СТАРТА",
                   "Проекты, шаблоны и инструменты — в одном месте.",
                   "docs/screenshots/Launcher.png", BLUE, logo),
        make_scene("projects", "02 / PROJECT MANAGER", "ПРОЕКТЫ ПОД КОНТРОЛЕМ",
                   "Поиск  •  Избранное  •  Недавние проекты",
                   "docs/screenshots/ProjectList.png", VIOLET, logo),
        make_scene("scene", "03 / SCENE WORKSPACE", "СОБИРАЙ МИРЫ",
                   "2D  •  3D  •  Scene Tree  •  Inspector",
                   "docs/screenshots/BevyScene.png", CYAN, logo),
        make_scene("forma", "04 / FORMA MODELING", "ФОРМИРУЙ ГЕОМЕТРИЮ",
                   "Параметрическое моделирование  •  GLB",
                   "docs/screenshots/BevyForma.png", VIOLET, logo),
        make_scene("rust", "05 / RUST TOOLING", "RUST — ВНУТРИ",
                   "rust-analyzer  •  Cargo  •  ECS",
                   "docs/screenshots/BevyScript.png", BLUE, logo),
        make_outro(logo),
    ]
    # Cover is a real 9:16 key visual from the opening scene.
    scenes[0].convert("RGB").save(outdir/"Bevy-Editor-TikTok-Cover.jpg", quality=94, optimize=True)
    audio_path = outdir/"original-synth-soundtrack.wav"
    synth_audio(audio_path)
    write_srt(outdir/"Bevy-Editor-TikTok-0.11.3.srt")

    video_path = outdir/"Bevy-Editor-TikTok-0.11.3-AfterEffectsStyle.mp4"
    with tempfile.TemporaryDirectory() as temp:
        silent = Path(temp)/"silent.mp4"
        cmd = [
            "ffmpeg", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
            "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
            "-an", "-c:v", "libx264", "-preset", "medium", "-crf", "17",
            "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(silent)
        ]
        proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            # First scene, then crossfade each following scene over the previous one.
            # Keep each shot's final frames for its transition; do not duplicate them.
            for frame in range(FRAMES_PER_SCENE-TRANSITION_FRAMES):
                proc.stdin.write(camera_frame(scenes[0], frame, 0).tobytes())
            for scene_index in range(1, len(scenes)):
                current = scenes[scene_index]
                previous = scenes[scene_index-1]
                # Blend the tail of the previous shot into the head of the new one.
                for k in range(TRANSITION_FRAMES):
                    a = (k+1)/(TRANSITION_FRAMES+1)
                    left = camera_frame(previous, FRAMES_PER_SCENE-TRANSITION_FRAMES+k, scene_index-1)
                    right = camera_frame(current, k, scene_index)
                    mixed = Image.blend(left, right, ease(a))
                    # Short cyan flash on the cut, like a restrained AE light hit.
                    flash_alpha = int(26 * math.sin(math.pi*a))
                    if flash_alpha:
                        overlay = Image.new("RGB", (W,H), (96, 213, 255))
                        mixed = Image.blend(mixed, overlay, flash_alpha/255)
                    proc.stdin.write(mixed.tobytes())
                # Intermediate shots stop before their transition tail; the final shot plays fully.
                end_frame = FRAMES_PER_SCENE if scene_index == len(scenes)-1 else FRAMES_PER_SCENE-TRANSITION_FRAMES
                for frame in range(TRANSITION_FRAMES, end_frame):
                    proc.stdin.write(camera_frame(current, frame, scene_index).tobytes())
            proc.stdin.close()
            stderr = proc.stderr.read().decode("utf-8", "replace")
            code = proc.wait()
            if code != 0:
                raise RuntimeError("FFmpeg video render failed:\n"+stderr[-5000:])
        finally:
            if proc.poll() is None:
                proc.kill()
        mux = [
            "ffmpeg", "-y", "-i", str(silent), "-i", str(audio_path),
            "-c:v", "copy", "-c:a", "aac", "-b:a", "192k",
            "-shortest", "-movflags", "+faststart", str(video_path)
        ]
        subprocess.run(mux, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    audio_path.unlink(missing_ok=True)
    print(f"Rendered: {video_path}")
    print(f"Duration: {DURATION:.2f}s | {W}x{H} | {FPS} fps")
    print(f"Size: {video_path.stat().st_size/1024/1024:.1f} MiB")

if __name__ == "__main__":
    main()
