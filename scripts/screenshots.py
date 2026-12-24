#!/usr/bin/env python3
"""Takes screenshots of the demo in a headless browser and compares them.

Each scene opens the launcher in a new page, so in a new session, and plays
a few steps: pointer movement, presses, and time passing. The page's clock
(`performance.now` and `requestAnimationFrame`) is replaced by one that
moves only when a step says so, and the browser renders in software, so a
scene draws the same pixels every time.

Comparisons, none of which needs images kept in the repository:

- WebGPU against WebGL 2, which must draw the same pixels, up to rounding.
- A scene that crashes the browser's GPU process against one that does
  not, which must draw the same pixels once the display has set its
  renderer up again.
- With --baseline REV, the same scenes drawn by revision REV, built in a
  worktree under the output directory, against the working tree.

Screenshots, and an image of each difference, go to target/screenshots/.
The exit status is 1 if a comparison fails.

Requires Python 3.10 or later, and Playwright and Pillow:

    pip install playwright pillow
    playwright install --with-deps chromium
"""

import argparse
import asyncio
import contextlib
import os
import shutil
import socket
import subprocess
import sys
import time
import urllib.request
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageChops
from playwright.async_api import async_playwright

ROOT = Path(__file__).resolve().parent.parent

# The page in CSS pixels, at two device pixels per CSS pixel. The display
# draws two device pixels per logical pixel, so positions in the scenes are
# both CSS and logical pixels.
VIEWPORT = {"width": 700, "height": 525}
DEVICE_SCALE = 2

# Software rendering for both APIs, so that the pixels do not depend on the
# machine's GPU.
BROWSER_FLAGS = [
    "--enable-unsafe-webgpu",
    "--enable-features=Vulkan",
    "--use-vulkan=swiftshader",
    "--use-webgpu-adapter=swiftshader",
    "--use-angle=swiftshader",
    "--ignore-gpu-blocklist",
]

# Replaces the page's clock with one that moves only when __advance is
# called, running the animation frames due on the way.
MANUAL_CLOCK = """
(() => {
  let now = 0;
  let frames = [];
  performance.now = () => now;
  window.requestAnimationFrame = (callback) => {
    frames.push(callback);
    return frames.length;
  };
  window.__frame = () => {
    const due = frames;
    frames = [];
    for (const callback of due) callback(now);
  };
  window.__advance = (ms, step) => {
    const end = now + ms;
    while (now < end) {
      now = Math.min(end, now + step);
      const due = frames;
      frames = [];
      for (const callback of due) callback(now);
    }
  };
})();
"""

# The time between two frames, in milliseconds.
FRAME_MS = 16
# How long, in real time, the app has to answer a press or a movement.
ROUND_TRIP_S = 0.25
# How long, in real time, the page has to connect, receive its first
# scene, and download its pictures.
LOAD_S = 3.0

# Software rendering is slow, and a screenshot waits for a frame.
SCREENSHOT_TIMEOUT_MS = 180_000

# Largest difference in any color component, out of 255, that the two
# renderers may show at a pixel.
RENDERER_TOLERANCE = 2
# Largest difference that is not counted as a change between revisions:
# drawing the same scene twice can differ by 1 at a few pixels.
REVISION_TOLERANCE = 1

# Where the launcher puts things in the viewport above.
CALCULATOR_ICON = (106, 106)
# The folder of demos, and its apps' icons once it is open.
FOLDER_ICON = (251, 106)
CARDS_ICON = (205, 248)
CALCULATOR_KEYS = {"7": (224, 278), "8": (308, 278), "×": (476, 278), "=": (476, 478)}
CARD = (350, 300)
CONTROLS_ICON = (350, 248)
# The red slider's knob, and the end of its track.
RED_KNOB = (308, 253)
RED_END = (420, 253)
INVERT_TOGGLE = (480, 393)
LIST_ICON = (495, 248)
# Over the list's rows.
LIST_ROWS = (350, 500)


@dataclass
class Wait:
    """Lets `ms` milliseconds of the page's time pass, drawing one frame at
    the end: animations depend only on the time, so the frames between
    would not change what is drawn, and each takes long in software."""

    ms: int


@dataclass
class Move:
    """Moves the mouse to (x, y)."""

    x: float
    y: float


@dataclass
class CrashGpu:
    """Crashes the browser's GPU process, and waits, without the page's
    time passing, until the display has set its renderer up again and
    downloaded its pictures again."""


@dataclass
class Click:
    """Presses and releases the mouse at (x, y)."""

    x: float
    y: float


@dataclass
class Press:
    """Presses the mouse at (x, y), without releasing it."""

    x: float
    y: float


@dataclass
class Release:
    """Releases the mouse where it is."""


@dataclass
class Wheel:
    """Turns the wheel where the mouse is by (dx, dy) pixels."""

    dx: float
    dy: float


def from_folder(icon):
    """Opens the folder and then the app whose icon is at `icon` in it."""
    return [Click(*FOLDER_ICON), Wait(800), Click(*icon)]


def key(label):
    return Click(*CALCULATOR_KEYS[label])


SCENES = {
    "home": [Wait(1000)],
    "hover": [Wait(500), Move(*CALCULATOR_ICON), Wait(1000)],
    "calculator": [
        Wait(500),
        Click(*CALCULATOR_ICON),
        Wait(1500),
        key("7"),
        key("×"),
        key("8"),
        key("="),
        Wait(500),
    ],
    "folder": [Wait(500), Click(*FOLDER_ICON), Wait(800)],
    "cards": [Wait(500), *from_folder(CARDS_ICON), Wait(1500), Click(*CARD), Wait(1500)],
    "slider": [
        Wait(500),
        *from_folder(CONTROLS_ICON),
        Wait(1500),
        Press(*RED_KNOB),
        Move((RED_KNOB[0] + RED_END[0]) / 2, RED_KNOB[1]),
        Move(*RED_END),
        Release(),
        Wait(500),
    ],
    "toggle": [Wait(500), *from_folder(CONTROLS_ICON), Wait(1500), Click(*INVERT_TOGGLE), Wait(500)],
    # The rows scrolled, and clipped to the list's rounded corners.
    "list": [
        Wait(500),
        *from_folder(LIST_ICON),
        Wait(1500),
        Move(*LIST_ROWS),
        Wheel(0, 250),
        Wait(500),
    ],
    # Must draw what "home" draws.
    "gpu-crash": [Wait(500), CrashGpu(), Wait(500)],
}

# Scenes that must draw the same pixels as another scene.
SAME_AS = {"gpu-crash": "home"}
# How long, in real time, the display may take to set its renderer up again.
RECOVERY_TIMEOUT_S = 60
# How long, in real time, the display has to download its pictures again.
PICTURES_S = 2.0


def main():
    parser = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--out", type=Path, default=ROOT / "target" / "screenshots", help="output directory"
    )
    parser.add_argument("--baseline", metavar="REV", help="also draw revision REV and compare")
    parser.add_argument(
        "--scene", action="append", choices=SCENES, help="draw only this scene (repeatable)"
    )
    parser.add_argument(
        "--no-build", action="store_true", help="use the working tree's existing build"
    )
    args = parser.parse_args()
    scenes = {name: SCENES[name] for name in args.scene or SCENES}

    failures = []
    current = args.out / "current"
    if not args.no_build:
        build(ROOT)
    shoot(ROOT, current, scenes)
    failures += compare_renderers(current, scenes)
    failures += compare_same_scenes(current, scenes)

    if args.baseline:
        source = args.out / "baseline-src"
        checkout(args.baseline, source)
        build(source)
        baseline = args.out / "baseline"
        shoot(source, baseline, scenes)
        failures += compare_revisions(baseline, current, scenes)

    print()
    if failures:
        print(f"{len(failures)} comparison(s) failed:")
        for failure in failures:
            print(f"  {failure}")
        sys.exit(1)
    print(f"All comparisons passed. Screenshots are in {args.out}.")


def build(tree):
    print(f"==> building {tree}")
    subprocess.run(["cargo", "build", "-p", "viewwire-demo-server"], cwd=tree, check=True)
    subprocess.run(["./scripts/build-web.sh"], cwd=tree, check=True)


def checkout(rev, source):
    """Checks `rev` out in a worktree at `source`, reusing it if it exists."""
    print(f"==> checking out {rev} in {source}")
    # Resolved here, since a name such as HEAD means something else inside
    # the worktree.
    rev = subprocess.run(
        ["git", "rev-parse", "--verify", f"{rev}^{{commit}}"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    if (source / ".git").exists():
        subprocess.run(["git", "checkout", "--quiet", "--detach", rev], cwd=source, check=True)
    else:
        source.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            ["git", "worktree", "add", "--quiet", "--detach", str(source), rev],
            cwd=ROOT,
            check=True,
        )


def shoot(tree, out, scenes):
    """Draws `scenes` with the demo server built in `tree`, into `out`."""
    if out.exists():
        shutil.rmtree(out)
    with demo_server(tree) as url:
        asyncio.run(shoot_all(url, out, scenes))


@contextlib.contextmanager
def demo_server(tree):
    port = free_port()
    binary = tree / "target" / "debug" / "viewwire-demo-server"
    command = [str(binary), "--listen", f"127.0.0.1:{port}", "--web-dir", str(tree / "web")]
    server = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    url = f"http://127.0.0.1:{port}"
    try:
        wait_until_served(url + "/")
        # The launcher's background photo is downloaded when the server
        # starts; it is served once it is ready.
        wait_until_served(url + "/images/andromeda.jpg", timeout_s=120)
        yield url
    finally:
        server.terminate()
        server.wait()


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def wait_until_served(url, timeout_s=30):
    deadline = time.monotonic() + timeout_s
    while True:
        try:
            with urllib.request.urlopen(url) as response:
                if response.status == 200:
                    return
        except OSError:
            pass
        if time.monotonic() > deadline:
            raise SystemExit(f"{url} was not served within {timeout_s} s")
        time.sleep(0.2)


async def shoot_all(url, out, scenes):
    async with async_playwright() as playwright:
        browser = await playwright.chromium.launch(args=BROWSER_FLAGS)
        try:
            for renderer in ("webgpu", "webgl"):
                for name, steps in scenes.items():
                    path = out / renderer / f"{name}.png"
                    print(f"==> {path}")
                    await shoot_scene(browser, f"{url}/?renderer={renderer}", steps, path)
        finally:
            await browser.close()


async def shoot_scene(browser, url, steps, path):
    page = await browser.new_page(viewport=VIEWPORT, device_scale_factor=DEVICE_SCALE)
    errors = []
    log = []
    # Warnings are expected while the GPU is lost.
    gpu_lost = False

    def on_console(message):
        log.append(message.text)
        if message.type in ("error", "warning") and not gpu_lost:
            errors.append(message.text)

    page.on("console", on_console)
    try:
        await page.add_init_script(MANUAL_CLOCK)
        await page.goto(url)
        # The page's Content Security Policy forbids inline styles, but not
        # setting one through the DOM.
        await page.evaluate("document.getElementById('viewwire-debug').style.display = 'none'")
        await run_frames(page, LOAD_S)
        for step in steps:
            if isinstance(step, Wait):
                await advance(page, step.ms, step=step.ms)
            elif isinstance(step, Move):
                await page.mouse.move(step.x, step.y)
                # Movement is reported with the next frame.
                await advance(page, FRAME_MS)
                await asyncio.sleep(ROUND_TRIP_S)
            elif isinstance(step, Click):
                await page.mouse.click(step.x, step.y)
                await asyncio.sleep(ROUND_TRIP_S)
                await advance(page, FRAME_MS)
            elif isinstance(step, Press):
                await page.mouse.move(step.x, step.y)
                await page.mouse.down()
                await asyncio.sleep(ROUND_TRIP_S)
                await advance(page, FRAME_MS)
            elif isinstance(step, Release):
                await page.mouse.up()
                await asyncio.sleep(ROUND_TRIP_S)
                await advance(page, FRAME_MS)
            elif isinstance(step, Wheel):
                await page.mouse.wheel(step.dx, step.dy)
                await asyncio.sleep(ROUND_TRIP_S)
                await advance(page, FRAME_MS)
            elif isinstance(step, CrashGpu):
                gpu_lost = True
                await crash_gpu(browser, page, log)
                gpu_lost = False
        # Draws whatever arrived after the last step.
        await advance(page, FRAME_MS)
        path.parent.mkdir(parents=True, exist_ok=True)
        await page.screenshot(path=path, timeout=SCREENSHOT_TIMEOUT_MS)
    finally:
        await page.close()
    if errors:
        raise SystemExit(f"{path}: the page reported: {errors}")


async def crash_gpu(browser, page, log):
    session = await browser.new_browser_cdp_session()
    try:
        await session.send("Browser.crashGpuProcess")
    finally:
        await session.detach()
    # The display notices the loss and sets its renderer up again in its
    # animation frames, which run here without the page's time passing.
    deadline = time.monotonic() + RECOVERY_TIMEOUT_S
    while not any("the renderer was set up again" in line for line in log):
        if time.monotonic() > deadline:
            raise SystemExit("the display did not set its renderer up again")
        await page.evaluate("__frame()")
        await asyncio.sleep(0.1)
    await run_frames(page, PICTURES_S)


async def run_frames(page, seconds):
    """Runs the page's animation frames for `seconds` of real time, without
    the page's time passing, so that the display can connect and download
    pictures, which it starts from its frames."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        await page.evaluate("__frame()")
        await asyncio.sleep(0.1)


async def advance(page, ms, step=FRAME_MS):
    """Moves the page's clock on by `ms` milliseconds, drawing a frame
    every `step`."""
    await page.evaluate(f"__advance({ms}, {step})")


def compare_renderers(shots, scenes):
    failures = []
    for name in scenes:
        webgpu = shots / "webgpu" / f"{name}.png"
        webgl = shots / "webgl" / f"{name}.png"
        largest, count = difference(webgpu, webgl, shots / "diff" / f"{name}.png")
        verdict = "ok" if largest <= RENDERER_TOLERANCE else "FAILED"
        print(f"{name}: WebGPU and WebGL 2 differ by up to {largest} at {count} pixels: {verdict}")
        if verdict != "ok":
            failures.append(f"{name}: the renderers differ by up to {largest}")
    return failures


def compare_same_scenes(shots, scenes):
    """Compares each scene of SAME_AS with the scene it must match."""
    failures = []
    for renderer in ("webgpu", "webgl"):
        for name, other in SAME_AS.items():
            if name not in scenes or other not in scenes:
                continue
            largest, count = difference(
                shots / renderer / f"{other}.png",
                shots / renderer / f"{name}.png",
                shots / "same-diff" / renderer / f"{name}.png",
            )
            verdict = "ok" if largest <= REVISION_TOLERANCE else "FAILED"
            print(
                f"{name} ({renderer}): differs from {other} at {count} pixels, "
                f"by up to {largest}: {verdict}"
            )
            if verdict != "ok":
                failures.append(f"{name} ({renderer}): differs from {other} by up to {largest}")
    return failures


def compare_revisions(baseline, current, scenes):
    failures = []
    for renderer in ("webgpu", "webgl"):
        for name in scenes:
            largest, count = difference(
                baseline / renderer / f"{name}.png",
                current / renderer / f"{name}.png",
                baseline.parent / "baseline-diff" / renderer / f"{name}.png",
            )
            verdict = "ok" if largest <= REVISION_TOLERANCE else "CHANGED"
            print(f"{name} ({renderer}): changed at {count} pixels, by up to {largest}: {verdict}")
            if verdict != "ok":
                failures.append(f"{name} ({renderer}): {count} pixels changed by up to {largest}")
    return failures


def difference(a, b, diff_path):
    """The largest difference of a color component between images `a` and
    `b`, and the number of pixels that differ. If any do, writes an image
    of where to `diff_path`."""
    first = Image.open(a).convert("RGB")
    second = Image.open(b).convert("RGB")
    if first.size != second.size:
        raise SystemExit(f"{a} and {b} differ in size")
    diff = ImageChops.difference(first, second)
    largest = max(high for _, high in diff.getextrema())
    if largest == 0:
        return 0, 0
    mask = diff.convert("L").point(lambda value: 255 if value else 0)
    count = mask.histogram()[255]
    # The second image, dimmed, with the differing pixels in red.
    marked = Image.blend(second, Image.new("RGB", second.size), 0.7)
    marked.paste((255, 0, 0), mask=mask)
    diff_path.parent.mkdir(parents=True, exist_ok=True)
    marked.save(diff_path)
    return largest, count


if __name__ == "__main__":
    os.chdir(ROOT)
    main()
