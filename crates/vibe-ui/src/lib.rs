use anyhow::Result;
use slint::{Color, ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use vibe_core::state::AppState;
use vibe_core::types::AnimationMode;

slint::include_modules!();

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match i % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn rgb_to_hsv(rgb: [f32; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (rgb[0], rgb[1], rgb[2]);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let s = if max == 0.0 { 0.0 } else { d / max };
    let h = if d == 0.0 {
        0.0
    } else if (max - r).abs() < f32::EPSILON {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if (max - g).abs() < f32::EPSILON {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, s, max)
}

fn wheel_coords_to_rgb(nx: f32, ny: f32) -> [f32; 3] {
    let dx = (nx - 0.5) * 2.0;
    let dy = (ny - 0.5) * 2.0;
    let sat = (dx * dx + dy * dy).sqrt().min(1.0);
    let hue = dy.atan2(dx) / std::f32::consts::TAU;
    hsv_to_rgb(hue, sat, 1.0)
}

fn rgb_to_wheel_coords(rgb: [f32; 3]) -> (f32, f32) {
    let (h, s, _) = rgb_to_hsv(rgb);
    let angle = h * std::f32::consts::TAU;
    let nx = 0.5 + 0.5 * s * angle.cos();
    let ny = 0.5 + 0.5 * s * angle.sin();
    (nx.clamp(0.0, 1.0), ny.clamp(0.0, 1.0))
}

fn rgb_to_slint_color(rgb: [f32; 3]) -> Color {
    Color::from_rgb_u8(
        (rgb[0].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0) as u8,
    )
}

fn generate_color_wheel_image() -> Image {
    const SIZE: u32 = 128;
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(SIZE, SIZE);
    let pixels = buffer.make_mut_slice();
    let half = (SIZE as f32) * 0.5;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = (x as f32 + 0.5 - half) / half;
            let dy = (y as f32 + 0.5 - half) / half;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = (y * SIZE + x) as usize;
            if dist <= 1.0 {
                let hue = dy.atan2(dx) / std::f32::consts::TAU;
                let rgb = hsv_to_rgb(hue, dist, 1.0);
                pixels[idx] = Rgba8Pixel {
                    r: (rgb[0] * 255.0) as u8,
                    g: (rgb[1] * 255.0) as u8,
                    b: (rgb[2] * 255.0) as u8,
                    a: 255,
                };
            } else {
                pixels[idx] = Rgba8Pixel { r: 22, g: 22, b: 24, a: 255 };
            }
        }
    }
    Image::from_rgba8(buffer)
}

fn load_album_art_image(art_url: &str) -> Option<Image> {
    let path_str = art_url.strip_prefix("file://").unwrap_or(art_url);
    let path = Path::new(path_str);
    if !path.exists() {
        return None;
    }
    let img = image::open(path).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), w, h);
    Some(Image::from_rgba8(buffer))
}

/// Launch the Slint settings & now-playing window.
pub fn run_settings_window(state: AppState) -> Result<()> {
    let window = SettingsWindow::new().map_err(|e| anyhow::anyhow!("Failed to create window: {:?}", e))?;

    let config = state.config();
    let media = state.media();

    window.set_color_wheel_img(generate_color_wheel_image());
    window.set_app_version(env!("CARGO_PKG_VERSION").into());
    window.set_gradient_index(if config.gradient_colors <= 1 { 0 } else { 1 });
    window.set_animation_index(match config.animation_mode {
        AnimationMode::OrbitTracer => 0,
        AnimationMode::BeatPulse => 1,
        AnimationMode::FluidWave => 2,
        AnimationMode::AmbientBreathe => 3,
        AnimationMode::SteadyGlow => 4,
    });
    window.set_tracer_enabled(config.tracer_enabled);
    window.set_tracer_width(config.tracer_width);
    window.set_glow_thickness(config.glow_thickness);
    window.set_glow_intensity(config.glow_intensity);
    window.set_override_album_color(config.override_album_color);
    window.set_keep_screen_awake(config.keep_screen_awake);
    window.set_check_updates_auto(config.check_updates_auto);

    let (px, py) = rgb_to_wheel_coords(config.primary_color);
    let (sx, sy) = rgb_to_wheel_coords(config.secondary_color);
    window.set_primary_x(px);
    window.set_primary_y(py);
    window.set_secondary_x(sx);
    window.set_secondary_y(sy);
    window.set_primary_preview(rgb_to_slint_color(config.primary_color));
    window.set_secondary_preview(rgb_to_slint_color(config.secondary_color));

    if !media.title.is_empty() {
        window.set_track_title(media.title.into());
        window.set_track_artist(media.artist.into());
        window.set_is_playing(media.playing);
    }

    let last_art_url: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    // Sync track metadata, album art, and active palette colors in real time
    let timer = slint::Timer::default();
    let state_for_timer = state.clone();
    let window_handle_timer = window.as_weak();
    let last_art_clone = last_art_url.clone();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(250), move || {
        if let Some(w) = window_handle_timer.upgrade() {
            let m = state_for_timer.media();
            let a = state_for_timer.audio();
            let cfg = state_for_timer.config();
            let pal = state_for_timer.palette();

            w.set_is_playing(m.playing);
            if m.playing {
                w.set_track_title(m.title.clone().into());
                w.set_track_artist(if m.artist.is_empty() { "Media Player".into() } else { m.artist.clone().into() });
            } else if !m.title.is_empty() {
                w.set_track_title(format!("[Paused] {}", m.title).into());
                w.set_track_artist(if m.artist.is_empty() { "Media Player".into() } else { m.artist.clone().into() });
            } else if a.energy > 0.02 {
                w.set_track_title("Active Audio Stream".into());
                w.set_track_artist("PipeWire Audio Capture".into());
            } else {
                w.set_track_title("No track playing".into());
                w.set_track_artist("Offline".into());
            }

            if !cfg.override_album_color {
                w.set_primary_preview(rgb_to_slint_color(pal.primary.to_array()));
                w.set_secondary_preview(rgb_to_slint_color(pal.secondary.to_array()));
            }

            if *last_art_clone.borrow() != m.art_url {
                *last_art_clone.borrow_mut() = m.art_url.clone();
                if let Some(url) = &m.art_url {
                    if let Some(img) = load_album_art_image(url) {
                        w.set_album_art(img);
                        w.set_has_album_art(true);
                    } else {
                        w.set_has_album_art(false);
                    }
                } else {
                    w.set_has_album_art(false);
                }
            }
        }
    });

    // Gradient mode changed
    let state_grad = state.clone();
    window.on_gradient_changed(move |idx| {
        let mut cfg = state_grad.config();
        cfg.gradient_colors = if idx == 0 { 1 } else { 2 };
        state_grad.set_config(cfg.clone());
        let _ = cfg.save();
    });

    // Animation mode changed
    let state_anim = state.clone();
    window.on_animation_changed(move |idx| {
        let mut cfg = state_anim.config();
        cfg.animation_mode = match idx {
            0 => AnimationMode::OrbitTracer,
            1 => AnimationMode::BeatPulse,
            2 => AnimationMode::FluidWave,
            3 => AnimationMode::AmbientBreathe,
            _ => AnimationMode::SteadyGlow,
        };
        state_anim.set_config(cfg.clone());
        let _ = cfg.save();
    });

    // Primary color wheel picked
    let state_prim = state.clone();
    let wh_prim = window.as_weak();
    window.on_primary_color_picked(move |nx, ny| {
        let rgb = wheel_coords_to_rgb(nx, ny);
        if let Some(w) = wh_prim.upgrade() {
            w.set_primary_preview(rgb_to_slint_color(rgb));
        }
        let mut cfg = state_prim.config();
        cfg.override_album_color = true;
        cfg.primary_color = rgb;
        state_prim.set_config(cfg.clone());
        let _ = cfg.save();
    });

    // Secondary color wheel picked
    let state_sec = state.clone();
    let wh_sec = window.as_weak();
    window.on_secondary_color_picked(move |nx, ny| {
        let rgb = wheel_coords_to_rgb(nx, ny);
        if let Some(w) = wh_sec.upgrade() {
            w.set_secondary_preview(rgb_to_slint_color(rgb));
        }
        let mut cfg = state_sec.config();
        cfg.override_album_color = true;
        cfg.secondary_color = rgb;
        state_sec.set_config(cfg.clone());
        let _ = cfg.save();
    });

    // Monochrome white preset
    let state_white = state.clone();
    let wh_white = window.as_weak();
    window.on_set_monochrome_white(move || {
        let white = [1.0, 1.0, 1.0];
        if let Some(w) = wh_white.upgrade() {
            let c = rgb_to_slint_color(white);
            w.set_primary_preview(c);
            w.set_secondary_preview(c);
            w.set_primary_x(0.5);
            w.set_primary_y(0.5);
            w.set_secondary_x(0.5);
            w.set_secondary_y(0.5);
        }
        let mut cfg = state_white.config();
        cfg.override_album_color = true;
        cfg.primary_color = white;
        cfg.secondary_color = white;
        state_white.set_config(cfg.clone());
        let _ = cfg.save();
    });

    // General settings changed
    let state_cfg = state.clone();
    let wh_cfg = window.as_weak();
    window.on_config_changed(move || {
        if let Some(w) = wh_cfg.upgrade() {
            let mut cfg = state_cfg.config();
            cfg.tracer_enabled = w.get_tracer_enabled();
            cfg.tracer_width = w.get_tracer_width();
            cfg.glow_thickness = w.get_glow_thickness();
            cfg.glow_intensity = w.get_glow_intensity();
            cfg.override_album_color = w.get_override_album_color();
            cfg.keep_screen_awake = w.get_keep_screen_awake();
            cfg.check_updates_auto = w.get_check_updates_auto();
            state_cfg.set_config(cfg.clone());
            let _ = cfg.save();
        }
    });

    // Check for updates feedback
    let wh_upd = window.as_weak();
    window.on_check_updates(move || {
        if let Some(w) = wh_upd.upgrade() {
            w.set_update_status("Up to date".into());
        }
    });

    // Close / quit window
    let wh_close = window.as_weak();
    window.on_close_window(move || {
        if let Some(w) = wh_close.upgrade() {
            let _ = w.hide();
        }
    });

    window.run().map_err(|e| anyhow::anyhow!("Slint run error: {:?}", e))?;
    Ok(())
}
