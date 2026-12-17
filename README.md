<div align="center">

<img src="assets/icon.svg" alt="slidrs icon" width="96" height="96" />

# slidrs

**Native, lightweight, and minimalist visual image comparator written in Rust.**

![Rust](https://img.shields.io/badge/Rust-1.88%2B-orange?style=flat-square&logo=rust&logoColor=white)
![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-222226?style=flat-square)
![Size](https://img.shields.io/badge/Binary-~6.3%20MB-222226?style=flat-square)
![License](https://img.shields.io/badge/License-MIT-222226?style=flat-square)

<br />

![slidrs demo](assets/demo.gif)

</div>

## Why

**slidrs** lets you inspect pixel-by-pixel differences between two images using an interactive split slider (**A / B**). It is built for workflows where every detail matters:

- **Photography and editing:** compare RAW developments, color grading, noise reduction, sharpness, upscaling, etc.
- **3D renders and UI design:** validate lighting, shading, or pixel-perfect layout iterations.
- **Web compression:** evaluate visual loss across formats (`PNG`, `JPEG`, `WebP`, etc.) with file sizes visible at a glance.

## Features

- **Flexible comparison:** switch between horizontal and vertical split, swap images, or center the divider in one click.
- **Synchronized zoom:** zoom in up to **16×** with the mouse wheel and pan smoothly while keeping both images perfectly aligned.
- **Fast image loading:** open multiple folders at once, filter by name, drag and drop files, or paste directly with `Ctrl+V`.
- **Clean, neutral interface:** dark, tint-free background that preserves accurate colors, auto-hiding bars, and true fullscreen mode.
- **Picks up where you left off:** optionally remembers your open folders, A/B selection, and window size for next time.
- **Multilingual UI:** English (default) and Spanish selectable live from the menu, backed by compile-time checked translations.

## Usage and Shortcuts

| Action | Shortcut |
| :--- | :--- |
| Toggle Horizontal / Vertical slider | `Space` |
| Swap images A and B | `S` or `X` |
| Center slider at 50% | `5` or double-click the divider line |
| Zoom / Pan | Mouse wheel / `+` `-` / right- or middle-click drag |
| Reset view (100%) | `R`, `F`, `0`, or double-click the canvas |
| Next / previous in B (or in A) | `←` `→` `↑` `↓` (`Shift` + arrows for A) |
| Select from thumbnail | Single click = **A** · Right click or double click = **B** (without overwriting A) |
| Open folders / Paste paths | `O` (`Ctrl+O`) / `Ctrl+V` / drag and drop |
| Show or hide library / labels | `Tab` / `L` |
| Fullscreen | `F11` (`Esc` to exit) |

**Supported formats:** `PNG`, `JPEG`, `WebP`, `BMP`, `GIF`, `TIFF`, `ICO`.

## Performance

**slidrs** compiles directly to native machine code with OpenGL GPU rendering (`eframe`/`egui` on Windows and Linux):

| Metric | slidrs |
| :--- | :--- |
| **Release binary** | **~6.3 MB** on Windows / **~10.7 MB** on Linux (single portable executable, no installer) |
| **Cold start** | **~0.5 s** to interactive window |
| **Memory usage (2 images + library)** | **~50 MB RAM** |
| **Decoding and thumbnails** | Dedicated background threads with atomic generation-based cancellation |
| **Runtime dependencies** | None (0% Electron, 0% Chromium, 0% Node.js) |

When browsing folders with dozens or hundreds of images, heavy decoding runs off the UI thread and stale requests are automatically canceled, keeping the slider responsive at all times.

## Download

Prebuilt portable binaries for **Windows (x64 & ARM64)** and **Linux (x64 & ARM64)** are available on the [Releases](https://github.com/jovolopez/slidrs/releases) page.

## Building from source

Requires [Rust](https://www.rust-lang.org/) `>= 1.88` (2024 edition):
- **Windows:** Windows SDK (`rc.exe` to embed the executable icon).
- **Linux (Debian/Ubuntu):** `sudo apt install pkg-config libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev`

```bash
git clone https://github.com/jovolopez/slidrs.git
cd slidrs
cargo build --release
```

The executable is output to `target/release/slidrs.exe` (Windows) or `target/release/slidrs` (Linux). You can also open folders or images directly from the command line:

```bash
slidrs "path/to/my_images"
slidrs "before.png" "after.png"
```

## Project structure

```text
src/
├── main.rs      # Entry point, frameless window, DWM (Win11), and window icon
├── app.rs       # Core state, folders, A/B slots, shortcuts, and fullscreen
├── ui_bars.rs   # L-shaped top bar, menu, library, and status bar
├── canvas.rs    # A/B viewer, synchronized zoom/pan, and split slider
├── widgets.rs   # Vector icons and custom controls
├── theme.rs     # Neutral dark palette and global styles
├── loader.rs    # Async threaded loading, thumbnails, natural sort, and clipboard
├── config.rs    # Lightweight config.ini persistence (zero dependencies)
└── i18n/        # Compile-time checked translations (en, es) — easy to extend
assets/
├── icon.svg     # Official vector icon source
├── icon.ico     # Multi-resolution icon (16–256 px) embedded via build.rs
└── demo.gif     # Animated capture for the README
```

## License

Licensed under the [MIT License](LICENSE).
