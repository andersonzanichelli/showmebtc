# Desktop Widget Window Styling and Linux Compositor Compatibility

Desktop widgets across Linux (X11/Wayland) and Windows face varying window manager capabilities regarding transparent, borderless, always-on-top windows.

## Decision

We configure the Tauri v2 window with `decorations: false`, `transparent: true`, and `alwaysOnTop: true`. To ensure high readability across both X11 and Wayland compositors (where native window transparency support varies or exhibits black backgrounds), the frontend container uses a semi-translucent dark background (`rgba(18, 18, 18, 0.85)`) with rounded corners, subtle border, and `backdrop-filter: blur(8px)`.

Drag behavior is enabled using `data-tauri-drag-region` on the outer layout container.

## Considered Options

- **Fully transparent background (`background: transparent`)**: Risk of illegibility over light desktop wallpapers and rendering quirks/black boxes on certain Wayland compositors without explicit layershell support.
