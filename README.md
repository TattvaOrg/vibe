# Lumn for Linux (AGS v2 + Astal + GTK4 CSS)

Ambient screen-edge rim lighting for Wayland, synced to music playback and album artwork.

## Features

- **Gaussian Edge Spill (GTK4 CSS):** Layered `inset` box-shadows and corner radial gradients create a soft, creamy ambient glow that hugs rounded corners with zero hard lines or OpenGL shader overhead.
- **Dynamic Album Art Palette (`AstalMpris` + `GdkPixbuf`):** Extracts the two most vibrant dominant colors from playing media (filtering out muddy grays, blacks, and whites) and cross-fades smoothly over `500ms`.
- **Audio-Reactive Beat Sync (`AstalCava` + PipeWire):** Reads low-frequency bass bars (20–150 Hz) at 60 FPS with fast attack and smooth exponential decay.
- **Zero-Intrusion Click-Through Overlay:** Fullscreen `Astal.Layer.OVERLAY` window with `Astal.Exclusivity.IGNORE` and an empty `Cairo.Region` input mask so all clicks, scrolls, and keybinds pass straight through.
- **Idle Zero-CPU Fade-Out:** Smoothly fades to `0%` opacity and stops polling when playback pauses or goes silent.
- **System Tray & Settings Popover:** Tune Music Sync vs. Static mode, custom hex colors, rim thickness, glow spread, corner radius, and target monitor (`all` or specific connector), persisted to `~/.config/ags/lumn/config.json`.

## System Dependencies

### Arch Linux (AUR / Extra)
```bash
sudo pacman -S cava gtk4-layer-shell
yay -S aylurs-gtk-shell libastal-mpris libastal-cava libastal-tray
```

### Fedora (COPR `solopasha/hyprland` or `astal`)
```bash
sudo dnf install cava gtk4-layer-shell aylurs-gtk-shell libastal-mpris libastal-cava libastal-tray
```

### Ubuntu / Debian
Install `cava` and `libgtk4-layer-shell0` from `apt`, and install `ags` + `libastal` (`astal-io`, `astal-gtk4`, `astal-mpris`, `astal-cava`, `astal-tray`) from the official Astal/AGS releases.

## Installation & Usage

```bash
./install.sh
ags run -d ~/.config/ags/lumn
```

Toggle the floating settings popover or switch modes via IPC:
```bash
ags request -i lumn toggle-settings
ags request -i lumn toggle-mode
```

## Project Structure

- `app.ts` — Multi-monitor overlay orchestration, reactive state bridge, and IPC request handler
- `widget/RimGlow.tsx` — Click-through fullscreen Wayland layer-shell overlay
- `widget/SettingsWindow.tsx` — Matte-dark floating settings popover
- `services/AudioSync.ts` & `services/AudioEnvelope.ts` — `AstalCava` PipeWire bass envelope tracker
- `services/AlbumColors.ts` & `services/ColorMath.ts` — `AstalMpris` listener + `GdkPixbuf` vibrant color extractor
- `services/CssBridge.ts` — Dynamic `Gtk.CssProvider` for layered inset glow styles
- `services/Config.ts` — `~/.config/ags/lumn/config.json` persistence & hot-reload
- `style.scss` / `style.css` — GTK4 theme and glow transition styles
