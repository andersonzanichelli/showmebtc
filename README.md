# showmebtc

A lightweight, cross-platform Tauri v2 desktop widget displaying **Sat/USD Rate** (how many **Satoshi (Sat)** equal 1 USD, rounded to the nearest integer) and **Bitcoin Price (BTC/USD)**.

## Features

- **Sat/USD Rate & Bitcoin Price (BTC/USD)**: Fetches BTC spot price on launch and polls every 300 seconds (5-minute interval, 5-second HTTP timeout) using Mempool.space as primary and Coinbase as immediate fallback (see [ADR-0001](docs/adr/0001-price-polling-and-fallback.md)).
- **Widget State Tracking**:
  - `ok`: Fresh fetch within 8 minutes (480s).
  - `stale`: 8–30 minutes without a successful update; cached values remain visible with reduced opacity and an amber status dot.
  - `error`: >30 minutes of consecutive failures (preserving cached values) or cold-start failure (`---` placeholders) with a red status dot.
- **Frameless, Draggable Overlay**: Compact (`200x72`), non-resizable, always-on-top window with a semi-translucent dark theme (`rgba(18, 18, 18, 0.85)`), rounded corners, backdrop blur, and monospace/`tabular-nums` typography (see [ADR-0002](docs/adr/0002-window-styling-and-wayland-compatibility.md)).
- **Context Menu & System Tray**: Right-click menu (`Refresh now`, `Hide widget`) and system tray icon (`Refresh now`, `Show/Hide`, `Quit`, plus left-click visibility toggle).
- **Configurable Precision**: `BTC_DECIMALS` in `src-tauri/src/main.rs` (`0..=2`, default `0`) controls decimal precision for **Bitcoin Price (BTC/USD)**.

## Project Structure

This project uses Tauri v2 (`src-tauri/`) with a zero-bundler static frontend (`src/`):

- `src-tauri/` — Rust backend, `tauri.conf.json`, `capabilities/default.json`, and app icons (`src-tauri/icons/`)
- `src/` — Static HTML/CSS/JS frontend (`index.html`, `style.css`, `main.js`)
- `tests/` — Frontend UI renderer tests (`tests/ui_renderer_test.js`)

## Prerequisites

### Common

- [Rust toolchain](https://rustup.rs/) (`rustc` and `cargo`)
- Tauri CLI v2 (optional for bundling):
  ```bash
  cargo install tauri-cli --version "^2.0.0"
  ```

### Linux (Debian / Ubuntu)

Install the required Tauri v2 system libraries and WebKitGTK/AppIndicator headers:

```bash
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  build-essential \
  curl \
  wget \
  file \
  libxdo-dev \
  libssl-dev \
  librsvg2-dev \
  patchelf
```

### Windows

- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (Desktop development with C++ workload)
- [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (preinstalled on Windows 10/11)

## Building & Running

### Development

On Linux or Windows (from the repository root):

```bash
# Run with Tauri CLI (recommended)
cargo tauri dev

# Or run the Rust/Tauri binary directly
cargo run --manifest-path src-tauri/Cargo.toml
```

### Production Build

On Linux (produces `.deb` / `.AppImage` bundles and release binary in `src-tauri/target/release/`):

```bash
cargo tauri build
```

On Windows (produces `.msi` / `.exe` NSIS installer and `showmebtc.exe` in `src-tauri/target/release/`):

```powershell
cargo tauri build
```

If you only need the compiled release binary without installer bundles:

```bash
cargo build --release --manifest-path src-tauri/Cargo.toml
```

## Running Tests

```bash
# Rust unit and local mock-HTTP-server tests
cargo test --manifest-path src-tauri/Cargo.toml

# Frontend UI renderer tests (Node.js or GJS)
node tests/ui_renderer_test.js
# or on GNOME/Linux without Node:
gjs tests/ui_renderer_test.js
```

## Linux Wayland vs. X11 Caveats

Desktop widgets behave differently across Linux display servers:

- **`alwaysOnTop` Behavior**:
  - **X11**: `alwaysOnTop: true` is honored directly by most window managers.
  - **Wayland**: Wayland compositors intentionally restrict client windows from self-promoting above other applications without explicit compositor support (such as `wlr-layer-shell` or compositor-specific window rules). On Wayland, `alwaysOnTop` may be ignored unless you configure a window rule in your compositor (e.g., GNOME, KDE KWin, Sway, or Hyprland) or run the app under XWayland (`GDK_BACKEND=x11`).
- **Window Transparency**:
  - **X11 / Wayland**: Native window transparency varies across compositors and can render as solid black boxes or become illegible over light wallpapers. Per [ADR-0002](docs/adr/0002-window-styling-and-wayland-compatibility.md), the widget uses a semi-translucent dark container (`rgba(18, 18, 18, 0.85)`) with rounded corners and `backdrop-filter: blur(8px)` so text remains legible even when compositor transparency is unavailable or degraded.
