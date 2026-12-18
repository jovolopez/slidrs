#!/usr/bin/env python3
"""Deterministically records `assets/demo.gif` using Rune headless capture + crisp cursor overlay.

Requirements:
  - Rust toolchain (builds `slidrs` with `--features tooling` unless `--skip-build` is passed)
  - Python 3 + Pillow (`pip install pillow`)
  - `ffmpeg` on PATH

Usage:
  python scripts/record_demo.py
  python scripts/record_demo.py --skip-build
"""

from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

REPO_ROOT = Path(__file__).resolve().parent.parent
DEMO_PHOTOS_DIR = REPO_ROOT / "assets" / "demo_photos"
OUT_GIF = REPO_ROOT / "assets" / "demo.gif"

W, H = 920, 579
SCALE = 2
FPS = 24
DT = 1.0 / FPS


def ease_in_out_cubic(u: float) -> float:
    u = max(0.0, min(1.0, u))
    if u < 0.5:
        return 4.0 * u * u * u
    return 1.0 - ((-2.0 * u + 2.0) ** 3) / 2.0


class Timeline:
    """Generates both Rune `--script` JSON events and per-frame cursor samples."""

    def __init__(self, start_x: float, start_y: float):
        self.t = 0.0
        self.x = start_x
        self.y = start_y
        self.events: list[dict] = []
        self.samples: list[tuple[float, float, float, str, bool]] = [
            (0.0, start_x, start_y, "arrow", False)
        ]
        self.clicks: list[tuple[float, float, float]] = []
        self.events.append(
            {"t": 0.0, "type": "move", "x": round(start_x, 2), "y": round(start_y, 2)}
        )

    def _push_sample(self, t: float, x: float, y: float, kind: str, pressed: bool) -> None:
        self.samples.append((t, x, y, kind, pressed))

    def hold(self, dur: float, kind: str = "arrow", pressed: bool = False) -> None:
        self.t += dur
        self._push_sample(self.t, self.x, self.y, kind, pressed)

    def glide(
        self,
        tx: float,
        ty: float,
        dur: float,
        kind_start: str = "arrow",
        kind_end: str = "arrow",
        pressed: bool = False,
        arc: float = 0.0,
    ) -> None:
        steps = max(2, int(round(dur * FPS)))
        sx, sy = self.x, self.y
        dx, dy = tx - sx, ty - sy
        dist = math.hypot(dx, dy) or 1.0
        nx, ny = -dy / dist, dx / dist
        t0 = self.t
        for i in range(1, steps + 1):
            u = i / steps
            e = ease_in_out_cubic(u)
            bend = math.sin(math.pi * u) * arc
            cx = sx + dx * e + nx * bend
            cy = sy + dy * e + ny * bend
            ti = t0 + dur * u
            kind = kind_end if u >= 0.72 else kind_start
            self.events.append(
                {"t": round(ti, 4), "type": "move", "x": round(cx, 2), "y": round(cy, 2)}
            )
            self._push_sample(ti, cx, cy, kind, pressed)
        self.t = t0 + dur
        self.x, self.y = tx, ty

    def down(self, kind: str) -> None:
        self.events.append(
            {"t": round(self.t, 4), "type": "down", "x": round(self.x, 2), "y": round(self.y, 2)}
        )
        self._push_sample(self.t, self.x, self.y, kind, True)

    def up(self, kind: str) -> None:
        self.events.append(
            {"t": round(self.t, 4), "type": "up", "x": round(self.x, 2), "y": round(self.y, 2)}
        )
        self._push_sample(self.t, self.x, self.y, kind, False)

    def click(self, kind: str = "hand", hold_s: float = 0.08) -> None:
        self.clicks.append((self.t, self.x, self.y))
        self.down(kind)
        self.hold(hold_s, kind=kind, pressed=True)
        self.up(kind)

    def wheel_zoom(self, steps: int, dy_per_step: float, dur: float, kind: str = "arrow") -> None:
        t0 = self.t
        for i in range(steps):
            ti = t0 + dur * (i / max(1, steps))
            self.events.append(
                {
                    "t": round(ti, 4),
                    "type": "wheel",
                    "x": round(self.x, 2),
                    "y": round(self.y, 2),
                    "dx": 0.0,
                    "dy": round(dy_per_step, 2),
                }
            )
            self._push_sample(ti, self.x, self.y, kind, False)
        self.t = t0 + dur
        self._push_sample(self.t, self.x, self.y, kind, False)

    def sample_at(self, t: float) -> tuple[float, float, str, bool]:
        if t <= self.samples[0][0]:
            return self.samples[0][1:]
        if t >= self.samples[-1][0]:
            return self.samples[-1][1:]
        lo, hi = 0, len(self.samples) - 1
        while lo + 1 < hi:
            mid = (lo + hi) // 2
            if self.samples[mid][0] <= t:
                lo = mid
            else:
                hi = mid
        t0, x0, y0, k0, p0 = self.samples[lo]
        t1, x1, y1, k1, _ = self.samples[hi]
        if t1 <= t0 + 1e-9:
            return (x1, y1, k1, p0)
        u = (t - t0) / (t1 - t0)
        return (x0 + (x1 - x0) * u, y0 + (y1 - y0) * u, k0 if u < 0.5 else k1, p0)


def build_choreography() -> Timeline:
    """Choreographed seamless loop matching the 920x579 `demo` scene layout."""
    handle = (574.0, 296.0)
    axis_h = (314.0, 19.0)
    axis_v = (342.0, 19.0)
    labels_btn = (733.0, 19.0)
    zoom_reset = (668.0, 19.0)
    menu_btn = (280.0, 19.0)
    start = (685.0, 395.0)

    tl = Timeline(*start)

    # 1. Opening beat -> glide to slider handle
    tl.hold(0.28, kind="arrow")
    tl.glide(*handle, dur=0.38, kind_start="arrow", kind_end="resize_ew", arc=-18.0)
    tl.hold(0.10, kind="resize_ew")

    # 2. Horizontal split sweep: left (20%) -> right (80%) -> center (50%)
    tl.down("resize_ew")
    tl.glide(381.0, 296.0, dur=0.58, kind_start="resize_ew", kind_end="resize_ew", pressed=True)
    tl.hold(0.14, kind="resize_ew", pressed=True)
    tl.glide(767.0, 296.0, dur=0.82, kind_start="resize_ew", kind_end="resize_ew", pressed=True)
    tl.hold(0.14, kind="resize_ew", pressed=True)
    tl.glide(574.0, 296.0, dur=0.46, kind_start="resize_ew", kind_end="resize_ew", pressed=True)
    tl.up("resize_ew")
    tl.hold(0.10, kind="resize_ew")

    # 3. Switch to Vertical split
    tl.glide(*axis_v, dur=0.44, kind_start="arrow", kind_end="hand", arc=-26.0)
    tl.hold(0.08, kind="hand")
    tl.click("hand", hold_s=0.08)
    tl.hold(0.14, kind="hand")

    # 4. Vertical split sweep: up (24%) -> down (76%) -> center (50%)
    tl.glide(*handle, dur=0.42, kind_start="arrow", kind_end="resize_ns", arc=22.0)
    tl.hold(0.08, kind="resize_ns")
    tl.down("resize_ns")
    tl.glide(574.0, 170.0, dur=0.54, kind_start="resize_ns", kind_end="resize_ns", pressed=True)
    tl.hold(0.14, kind="resize_ns", pressed=True)
    tl.glide(574.0, 421.0, dur=0.76, kind_start="resize_ns", kind_end="resize_ns", pressed=True)
    tl.hold(0.14, kind="resize_ns", pressed=True)
    tl.glide(574.0, 296.0, dur=0.44, kind_start="resize_ns", kind_end="resize_ns", pressed=True)
    tl.up("resize_ns")
    tl.hold(0.10, kind="resize_ns")

    # 5. Switch back to Horizontal split
    tl.glide(*axis_h, dur=0.42, kind_start="arrow", kind_end="hand", arc=-24.0)
    tl.hold(0.06, kind="hand")
    tl.click("hand", hold_s=0.08)
    tl.hold(0.12, kind="hand")

    # 6. Toggle floating A/B labels -> zoom in to 200% -> drag slider -> reset zoom -> labels off
    tl.glide(*labels_btn, dur=0.44, kind_start="arrow", kind_end="hand", arc=16.0)
    tl.hold(0.06, kind="hand")
    tl.click("hand", hold_s=0.08)
    tl.hold(0.16, kind="hand")

    tl.glide(*handle, dur=0.38, kind_start="arrow", kind_end="resize_ew", arc=18.0)
    tl.wheel_zoom(steps=6, dy_per_step=46.2, dur=0.34, kind="resize_ew")
    tl.hold(0.14, kind="resize_ew")
    tl.down("resize_ew")
    tl.glide(470.0, 296.0, dur=0.40, kind_start="resize_ew", kind_end="resize_ew", pressed=True)
    tl.glide(640.0, 296.0, dur=0.46, kind_start="resize_ew", kind_end="resize_ew", pressed=True)
    tl.glide(574.0, 296.0, dur=0.30, kind_start="resize_ew", kind_end="resize_ew", pressed=True)
    tl.up("resize_ew")
    tl.hold(0.10, kind="resize_ew")

    tl.glide(*zoom_reset, dur=0.38, kind_start="arrow", kind_end="hand", arc=18.0)
    tl.hold(0.06, kind="hand")
    tl.click("hand", hold_s=0.08)
    tl.hold(0.14, kind="hand")

    tl.glide(*labels_btn, dur=0.22, kind_start="hand", kind_end="hand", arc=-6.0)
    tl.click("hand", hold_s=0.08)
    tl.hold(0.14, kind="hand")

    # 7. Open menu popup, hover smoothly, close menu
    tl.glide(*menu_btn, dur=0.48, kind_start="arrow", kind_end="hand", arc=-18.0)
    tl.hold(0.06, kind="hand")
    tl.click("hand", hold_s=0.08)
    tl.hold(0.18, kind="hand")
    tl.glide(350.0, 108.0, dur=0.34, kind_start="arrow", kind_end="hand", arc=10.0)
    tl.hold(0.32, kind="hand")
    tl.glide(350.0, 226.0, dur=0.34, kind_start="hand", kind_end="hand", arc=6.0)
    tl.hold(0.32, kind="hand")
    tl.glide(*menu_btn, dur=0.36, kind_start="arrow", kind_end="hand", arc=-14.0)
    tl.hold(0.06, kind="hand")
    tl.click("hand", hold_s=0.08)
    tl.hold(0.14, kind="hand")

    # 8. Glide seamlessly back to the opening cursor position
    tl.glide(*start, dur=0.44, kind_start="arrow", kind_end="arrow", arc=24.0)
    tl.hold(0.22, kind="arrow")

    return tl


def make_cursor_sprites(scale: int = 2) -> dict[str, tuple[Image.Image, int, int]]:
    """Builds 4x supersampled anti-aliased cursor sprites with subtle drop shadows."""
    ss = 4
    m = scale * ss

    def finalize(canvas: Image.Image, hot_x: int, hot_y: int) -> tuple[Image.Image, int, int]:
        alpha = canvas.split()[3]
        shadow = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
        shadow_mask = alpha.point(lambda a: int(a * 0.42))
        shadow.paste((0, 0, 0, 255), (int(1.2 * m), int(2.2 * m)), shadow_mask)
        shadow = shadow.filter(ImageFilter.GaussianBlur(radius=1.8 * m))
        combined = Image.alpha_composite(shadow, canvas)
        out = combined.resize(
            (max(1, combined.width // ss), max(1, combined.height // ss)),
            Image.Resampling.LANCZOS,
        )
        return out, hot_x // ss, hot_y // ss

    sprites: dict[str, tuple[Image.Image, int, int]] = {}
    pad = 8 * m
    aw, ah = 36 * m, 36 * m

    # Arrow cursor
    c = Image.new("RGBA", (aw, ah), (0, 0, 0, 0))
    d = ImageDraw.Draw(c)
    ox, oy = pad, pad
    pts = [
        (ox + 0.0 * m, oy + 0.0 * m),
        (ox + 0.0 * m, oy + 17.5 * m),
        (ox + 4.3 * m, oy + 13.4 * m),
        (ox + 7.4 * m, oy + 20.2 * m),
        (ox + 9.9 * m, oy + 19.0 * m),
        (ox + 6.8 * m, oy + 12.2 * m),
        (ox + 12.4 * m, oy + 12.2 * m),
    ]
    d.polygon(pts, fill=(18, 18, 22, 255))
    d.line(pts + [pts[0]], fill=(18, 18, 22, 255), width=int(2.4 * m), joint="curve")
    d.polygon(pts, fill=(252, 252, 255, 255))
    sprites["arrow"] = finalize(c, ox, oy)

    # Pointing hand cursor
    c = Image.new("RGBA", (aw, ah), (0, 0, 0, 0))
    d = ImageDraw.Draw(c)
    hx, hy = pad + 6 * m, pad + 2 * m
    hand_pts = [
        (hx - 1.3 * m, hy + 0.5 * m),
        (hx - 0.5 * m, hy - 0.2 * m),
        (hx + 0.8 * m, hy - 0.2 * m),
        (hx + 1.5 * m, hy + 0.6 * m),
        (hx + 1.5 * m, hy + 6.8 * m),
        (hx + 3.0 * m, hy + 6.0 * m),
        (hx + 4.4 * m, hy + 6.4 * m),
        (hx + 4.4 * m, hy + 7.5 * m),
        (hx + 5.8 * m, hy + 6.8 * m),
        (hx + 7.2 * m, hy + 7.3 * m),
        (hx + 7.2 * m, hy + 8.6 * m),
        (hx + 8.4 * m, hy + 8.1 * m),
        (hx + 9.5 * m, hy + 8.8 * m),
        (hx + 9.5 * m, hy + 13.8 * m),
        (hx + 8.2 * m, hy + 17.5 * m),
        (hx + 6.8 * m, hy + 19.0 * m),
        (hx + 0.2 * m, hy + 19.0 * m),
        (hx - 1.6 * m, hy + 16.4 * m),
        (hx - 5.2 * m, hy + 12.2 * m),
        (hx - 5.4 * m, hy + 10.7 * m),
        (hx - 4.0 * m, hy + 9.8 * m),
        (hx - 2.4 * m, hy + 10.6 * m),
        (hx - 1.3 * m, hy + 11.6 * m),
    ]
    d.polygon(hand_pts, fill=(18, 18, 22, 255))
    d.line(hand_pts + [hand_pts[0]], fill=(18, 18, 22, 255), width=int(2.3 * m), joint="curve")
    d.polygon(hand_pts, fill=(252, 252, 255, 255))
    for fx, fy0, fy1 in [(1.5, 7.2, 11.2), (4.4, 7.6, 11.6), (7.2, 8.7, 12.0)]:
        d.line(
            [(hx + fx * m, hy + fy0 * m), (hx + fx * m, hy + fy1 * m)],
            fill=(45, 45, 52, 220),
            width=int(0.9 * m),
        )
    sprites["hand"] = finalize(c, hx, hy)

    # Horizontal resize cursor
    c = Image.new("RGBA", (aw, ah), (0, 0, 0, 0))
    d = ImageDraw.Draw(c)
    cx, cy = aw // 2, ah // 2
    ew_pts = [
        (cx - 10.5 * m, cy),
        (cx - 5.2 * m, cy - 4.5 * m),
        (cx - 5.2 * m, cy - 1.4 * m),
        (cx + 5.2 * m, cy - 1.4 * m),
        (cx + 5.2 * m, cy - 4.5 * m),
        (cx + 10.5 * m, cy),
        (cx + 5.2 * m, cy + 4.5 * m),
        (cx + 5.2 * m, cy + 1.4 * m),
        (cx - 5.2 * m, cy + 1.4 * m),
        (cx - 5.2 * m, cy + 4.5 * m),
    ]
    d.polygon(ew_pts, fill=(18, 18, 22, 255))
    d.line(ew_pts + [ew_pts[0]], fill=(18, 18, 22, 255), width=int(2.3 * m), joint="curve")
    d.polygon(ew_pts, fill=(252, 252, 255, 255))
    sprites["resize_ew"] = finalize(c, cx, cy)

    # Vertical resize cursor
    c = Image.new("RGBA", (aw, ah), (0, 0, 0, 0))
    d = ImageDraw.Draw(c)
    ns_pts = [(cx + (py - cy), cy + (px - cx)) for (px, py) in ew_pts]
    d.polygon(ns_pts, fill=(18, 18, 22, 255))
    d.line(ns_pts + [ns_pts[0]], fill=(18, 18, 22, 255), width=int(2.3 * m), joint="curve")
    d.polygon(ns_pts, fill=(252, 252, 255, 255))
    sprites["resize_ns"] = finalize(c, cx, cy)

    return sprites


def main() -> None:
    parser = argparse.ArgumentParser(description="Record assets/demo.gif via Rune headless capture.")
    parser.add_argument("--skip-build", action="store_true", help="Reuse existing target/debug/slidrs binary.")
    parser.add_argument("--out", type=Path, default=OUT_GIF, help="Output GIF path (default: assets/demo.gif).")
    args = parser.parse_args()

    if not args.skip_build:
        print("Building slidrs with --features tooling...")
        subprocess.run(
            ["cargo", "build", "--features", "tooling"],
            cwd=REPO_ROOT,
            check=True,
        )

    exe_name = "slidrs.exe" if os.name == "nt" else "slidrs"
    slidrs_exe = REPO_ROOT / "target" / "debug" / exe_name
    if not slidrs_exe.is_file():
        raise SystemExit(f"Missing binary: {slidrs_exe}")

    tl = build_choreography()
    total_frames = int(round(tl.t * FPS))
    print(f"Choreography: {tl.t:.2f}s ({total_frames} frames @ {FPS} fps, {len(tl.events)} events)")

    with tempfile.TemporaryDirectory(prefix="slidrs_demo_") as tmp:
        tmp_dir = Path(tmp)
        script_path = tmp_dir / "demo_script.json"
        raw_dir = tmp_dir / "frames_raw"
        comp_dir = tmp_dir / "frames_comp"
        palette_path = tmp_dir / "palette.png"
        raw_dir.mkdir()
        comp_dir.mkdir()

        script_path.write_text(json.dumps(tl.events), encoding="utf-8")

        env = os.environ.copy()
        if DEMO_PHOTOS_DIR.is_dir():
            env["SLIDRS_DEMO_DIR"] = str(DEMO_PHOTOS_DIR)

        print("Capturing headless frames...")
        subprocess.run(
            [
                str(slidrs_exe),
                "--scene", "demo",
                "--size", f"{W}x{H}",
                "--scale", str(SCALE),
                "--fps", str(FPS),
                "--frames", str(total_frames),
                "--script", str(script_path),
                "--out", str(raw_dir),
            ],
            cwd=REPO_ROOT,
            env=env,
            check=True,
        )

        raw_files = sorted(raw_dir.glob("*.png"))
        if not raw_files:
            raise SystemExit("No frames captured.")

        sprites = make_cursor_sprites(scale=SCALE)
        print(f"Compositing cursor onto {len(raw_files)} frames and downsampling to {W}x{H}...")

        for idx, fpath in enumerate(raw_files):
            # Script events at timestamp t take effect on the frame rendered right after t.
            t_cursor = max(0.0, (idx - 1) * DT)
            x, y, kind, pressed = tl.sample_at(t_cursor)
            img = Image.open(fpath).convert("RGBA")

            overlay = None
            for ct, cx, cy in tl.clicks:
                age = t_cursor - ct
                if 0.0 <= age <= 0.28:
                    u = age / 0.28
                    r = (5.0 + 15.0 * (1.0 - (1.0 - u) ** 2)) * SCALE
                    alpha = int(round(190 * (1.0 - u) ** 1.6))
                    if alpha > 2:
                        if overlay is None:
                            overlay = Image.new("RGBA", img.size, (0, 0, 0, 0))
                        od = ImageDraw.Draw(overlay)
                        px, py = cx * SCALE, cy * SCALE
                        od.ellipse(
                            [px - r, py - r, px + r, py + r],
                            fill=(255, 255, 255, alpha // 5),
                            outline=(255, 255, 255, alpha),
                            width=max(2, int(1.6 * SCALE)),
                        )
            if overlay is not None:
                img = Image.alpha_composite(img, overlay)

            sprite, hx, hy = sprites[kind]
            if pressed and kind == "hand":
                sw = max(1, int(round(sprite.width * 0.92)))
                sh = max(1, int(round(sprite.height * 0.92)))
                sprite = sprite.resize((sw, sh), Image.Resampling.LANCZOS)
                hx, hy = int(round(hx * 0.92)), int(round(hy * 0.92))

            img.alpha_composite(sprite, (int(round(x * SCALE)) - hx, int(round(y * SCALE)) - hy))
            img.convert("RGB").resize((W, H), Image.Resampling.LANCZOS).save(
                comp_dir / f"frame_{idx:04d}.png",
                compress_level=1,
            )

        print(f"Encoding palette GIF -> {args.out}...")
        subprocess.run(
            [
                "ffmpeg", "-y", "-v", "error",
                "-framerate", str(FPS),
                "-i", str(comp_dir / "frame_%04d.png"),
                "-vf", "palettegen=max_colors=224:stats_mode=diff",
                str(palette_path),
            ],
            check=True,
        )
        subprocess.run(
            [
                "ffmpeg", "-y", "-v", "error",
                "-framerate", str(FPS),
                "-i", str(comp_dir / "frame_%04d.png"),
                "-i", str(palette_path),
                "-lavfi", "paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
                "-loop", "0",
                str(args.out),
            ],
            check=True,
        )

    size_kb = args.out.stat().st_size / 1024.0
    print(f"Done: {args.out} ({size_kb:.1f} KB, {len(raw_files)} frames @ {FPS} fps)")


if __name__ == "__main__":
    main()
