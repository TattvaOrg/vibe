# Lumn for Linux (Tauri v2 + Wayland Layer-Shell)

Ambient screen-edge rim lighting for Wayland, synced to music playback and album artwork—built with **Tauri v2** (Rust backend + TypeScript/HTML/CSS frontend) without AGS or raw OpenGL/GLSL shaders.

## One-Line Install (Pre-built Binary, Zero Build Deps)

```bash
curl -fsSL https://raw.githubusercontent.com/TattvaOrg/vibe/main/install.sh | sh
```

Installs the standalone `lumn` binary to `~/.local/bin/lumn` and a `.desktop` entry to `~/.local/share/applications/lumn.desktop`.

## Features

- **Creamy Gaussian Edge Spill (CSS):** Layered `inset` box-shadows and corner radial gradients composited natively by WebKitGTK, with smooth `500ms` color cross-fades and `80ms` beat-reactive spread.
- **Click-Through Wayland Layer-Shell Overlay:** `gtk-layer-shell` (`Layer::Overlay`, `exclusive_zone(-1)`, `KeyboardMode::None`, empty `cairo::Region` input shape) so all clicks, scrolls, and keybinds pass straight through.
- **PipeWire Loopback Bass Detection:** `pipewire-rs` (`stream.capture.sink = true`) + `rustfft` isolates 20–150 Hz bass with fast attack and smooth decay, pausing emission when silent (0% CPU at idle).
- **Dynamic Album Art Colors:** `zbus` MPRIS2 listener + `image` / `color-thief` extracts the two most vibrant dominant colors (filtering out darks, muddy grays, and whites) from `file://` and `https://` artwork.
- **System Tray & Matte-Dark Settings UI:** Toggle Music Sync vs. Static mode, custom hex color overrides, rim thickness, glow spread, corner radius, and target monitor (`~/.config/lumn-tauri/config.json`).

## Building from Source (`cargo tauri dev` / `cargo tauri build`)

Required Linux system packages:

- **Arch Linux:** `sudo pacman -S webkit2gtk-4.1 gtk3 gtk-layer-shell pipewire dbus libayatana-appindicator`
- **Ubuntu / Debian:** `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libgtk-layer-shell-dev libpipewire-0.3-dev libspa-0.2-dev libdbus-1-dev libayatana-appindicator3-dev`
- **Fedora:** `sudo dnf install webkit2gtk4.1-devel gtk3-devel gtk-layer-shell-devel pipewire-devel dbus-devel libayatana-appindicator-gtk3-devel`

```bash
npm install
npm run tauri dev
```
