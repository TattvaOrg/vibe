use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

use anyhow::{Context, Result};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};

use crate::types::{AnimationMode, BeatSensitivity, TracerDirection};

/// Top-level configuration persisted in `~/.config/vibe/config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VibConfig {
    /// Pixel width of the glow ring.
    #[serde(default = "default_glow_thickness")]
    pub glow_thickness: f32,

    /// How quickly the glow fades outward (0.0–1.0).
    #[serde(default = "default_glow_diffusion")]
    pub glow_diffusion: f32,

    /// Peak brightness of the glow (0.0–1.0).
    #[serde(default = "default_glow_intensity")]
    pub glow_intensity: f32,

    /// Whether the orbiting tracer is drawn.
    #[serde(default = "default_tracer_enabled")]
    pub tracer_enabled: bool,

    /// Tracer orbit speed multiplier.
    #[serde(default = "default_tracer_speed")]
    pub tracer_speed: f32,

    /// Length of the tracer tail relative to the perimeter (0.15–1.0).
    #[serde(default = "default_tracer_tail_length")]
    pub tracer_tail_length: f32,

    /// Tracer movement direction (Clockwise or CounterClockwise).
    #[serde(default = "default_tracer_direction")]
    pub tracer_direction: TracerDirection,

    /// Width/thickness of the moving tracer line in pixels (1.0–24.0).
    #[serde(default = "default_tracer_width")]
    pub tracer_width: f32,

    /// Bloom / glow intensity around the moving tracer line (0.0–1.0).
    #[serde(default = "default_tracer_glow")]
    pub tracer_glow: f32,

    /// Whether periodic pause and move mode is enabled.
    #[serde(default = "default_tracer_pause_enabled")]
    pub tracer_pause_enabled: bool,

    /// Distance to travel before taking a pause (in screen perimeter laps, 0.25 to 3.0).
    #[serde(default = "default_tracer_run_length")]
    pub tracer_run_length: f32,

    /// Duration of the pause in milliseconds (100ms to 10000ms).
    #[serde(default = "default_tracer_pause_duration_ms")]
    pub tracer_pause_duration_ms: u32,

    /// Whether the tracer pulses with a charging bloom surge while paused.
    #[serde(default = "default_tracer_pause_charge_up")]
    pub tracer_pause_charge_up: bool,

    /// Whether heavy bass beats can trigger an energetic launch breakout during pause.
    #[serde(default = "default_tracer_pause_beat_breakout")]
    pub tracer_pause_beat_breakout: bool,

    /// Beat-detection sensitivity preset.
    #[serde(default)]
    pub beat_sensitivity: BeatSensitivity,

    /// Active animation style.
    #[serde(default)]
    pub animation_mode: AnimationMode,

    /// Number of gradient colors (1 or 2).
    #[serde(default = "default_gradient_colors")]
    pub gradient_colors: u8,

    /// Override album art colors with custom Primary / Secondary colors.
    #[serde(default)]
    pub override_album_color: bool,

    /// Keep display awake while vibe is running.
    #[serde(default)]
    pub keep_screen_awake: bool,

    /// Automatically check for updates.
    #[serde(default = "default_check_updates_auto")]
    pub check_updates_auto: bool,

    /// Primary glow colour (linear RGB).
    #[serde(default = "default_primary_color")]
    pub primary_color: [f32; 3],

    /// Secondary glow colour (linear RGB).
    #[serde(default = "default_secondary_color")]
    pub secondary_color: [f32; 3],

    /// Blend weight toward primary colour (0.0–1.0).
    #[serde(default = "default_color_weight")]
    pub color_weight: f32,

    /// Window corner radius in pixels.
    #[serde(default = "default_corner_radius")]
    pub corner_radius: f32,

    /// Gap between the glow ring and the screen edge in pixels.
    #[serde(default = "default_screen_inset")]
    pub screen_inset: f32,

    /// Whether the now-playing overlay is visible.
    #[serde(default = "default_now_playing_visible")]
    pub now_playing_visible: bool,

    /// Whether the overlay auto-hides after inactivity.
    #[serde(default = "default_now_playing_auto_hide")]
    pub now_playing_auto_hide: bool,

    /// Seconds before auto-hiding the overlay.
    #[serde(default = "default_now_playing_auto_hide_secs")]
    pub now_playing_auto_hide_secs: u32,

    /// Target monitor connector name (e.g. "eDP-1") or "all".
    #[serde(default = "default_target_monitor")]
    pub target_monitor: String,

    /// High-level mode ("music_sync" | "static") for lumn-linux config compatibility.
    #[serde(default)]
    pub mode: Option<String>,

    /// Optional hex color overrides for [primary, secondary] (e.g. ["#FF5500", "#00AAFF"]).
    #[serde(default)]
    pub override_colors: Option<[String; 2]>,

    /// Normalized border thickness (0.01 to 0.2). When set, overrides `glow_thickness`.
    #[serde(default)]
    pub thickness: Option<f32>,

    /// Normalized glow spread / falloff softness (0.01 to 0.5). When set, overrides `glow_diffusion`.
    #[serde(default)]
    pub glow_spread: Option<f32>,
}

// ── serde default helpers ────────────────────────────────────────────

fn default_glow_thickness() -> f32 { 48.0 }
fn default_glow_diffusion() -> f32 { 0.65 }
fn default_glow_intensity() -> f32 { 0.75 }
fn default_tracer_enabled() -> bool { true }
fn default_tracer_speed() -> f32 { 1.0 }
fn default_tracer_tail_length() -> f32 { 0.45 }
fn default_tracer_direction() -> TracerDirection { TracerDirection::Clockwise }
fn default_tracer_width() -> f32 { 2.0 }
fn default_tracer_glow() -> f32 { 0.7 }
fn default_tracer_pause_enabled() -> bool { false }
fn default_tracer_run_length() -> f32 { 1.0 }
fn default_tracer_pause_duration_ms() -> u32 { 2500 }
fn default_tracer_pause_charge_up() -> bool { true }
fn default_tracer_pause_beat_breakout() -> bool { true }
fn default_gradient_colors() -> u8 { 2 }
fn default_check_updates_auto() -> bool { true }
fn default_primary_color() -> [f32; 3] { [0.22, 0.74, 0.97] }
fn default_secondary_color() -> [f32; 3] { [0.39, 0.40, 0.95] }
fn default_color_weight() -> f32 { 0.6 }
fn default_corner_radius() -> f32 { 32.0 }
fn default_screen_inset() -> f32 { 4.0 }
fn default_now_playing_visible() -> bool { true }
fn default_now_playing_auto_hide() -> bool { true }
fn default_now_playing_auto_hide_secs() -> u32 { 5 }
fn default_target_monitor() -> String { "all".to_string() }

impl Default for VibConfig {
    fn default() -> Self {
        Self {
            glow_thickness: default_glow_thickness(),
            glow_diffusion: default_glow_diffusion(),
            glow_intensity: default_glow_intensity(),
            tracer_enabled: default_tracer_enabled(),
            tracer_speed: default_tracer_speed(),
            tracer_tail_length: default_tracer_tail_length(),
            tracer_direction: default_tracer_direction(),
            tracer_width: default_tracer_width(),
            tracer_glow: default_tracer_glow(),
            tracer_pause_enabled: default_tracer_pause_enabled(),
            tracer_run_length: default_tracer_run_length(),
            tracer_pause_duration_ms: default_tracer_pause_duration_ms(),
            tracer_pause_charge_up: default_tracer_pause_charge_up(),
            tracer_pause_beat_breakout: default_tracer_pause_beat_breakout(),
            beat_sensitivity: BeatSensitivity::default(),
            animation_mode: AnimationMode::default(),
            gradient_colors: default_gradient_colors(),
            override_album_color: false,
            keep_screen_awake: false,
            check_updates_auto: default_check_updates_auto(),
            primary_color: default_primary_color(),
            secondary_color: default_secondary_color(),
            color_weight: default_color_weight(),
            corner_radius: default_corner_radius(),
            screen_inset: default_screen_inset(),
            now_playing_visible: default_now_playing_visible(),
            now_playing_auto_hide: default_now_playing_auto_hide(),
            now_playing_auto_hide_secs: default_now_playing_auto_hide_secs(),
            target_monitor: default_target_monitor(),
            mode: None,
            override_colors: None,
            thickness: None,
            glow_spread: None,
        }
    }
}

impl VibConfig {
    /// Return the directory that holds the configuration file.
    ///
    /// Prefers `~/.config/lumn-linux` if `~/.config/lumn-linux/config.toml` exists,
    /// otherwise uses the standard `vibe` config directory (`~/.config/vibe`).
    fn config_dir() -> PathBuf {
        let mut lumn_dir = dirs_fallback_home();
        lumn_dir.push(".config");
        lumn_dir.push("lumn-linux");
        if lumn_dir.join("config.toml").exists() {
            return lumn_dir;
        }

        directories::ProjectDirs::from("", "", "vibe")
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_else(|| {
                let mut p = dirs_fallback_home();
                p.push(".config");
                p.push("vibe");
                p
            })
    }

    /// Returns true if the config explicitly selects `"static"` mode (or `SteadyGlow`).
    pub fn is_static_mode(&self) -> bool {
        if let Some(ref m) = self.mode {
            return m.eq_ignore_ascii_case("static");
        }
        matches!(self.animation_mode, AnimationMode::SteadyGlow)
    }

    /// Returns overridden `[primary, secondary]` RGB colors in `0.0..=1.0`, if configured.
    pub fn resolved_override_colors(&self) -> Option<([f32; 3], [f32; 3])> {
        if let Some([ref p_hex, ref s_hex]) = self.override_colors {
            if let (Some(p), Some(s)) = (parse_hex_rgb(p_hex), parse_hex_rgb(s_hex)) {
                return Some((p, s));
            }
        }
        if self.override_album_color {
            return Some((self.primary_color, self.secondary_color));
        }
        None
    }

    /// Effective border thickness in pixels (supporting normalized `thickness` 0.01..0.2).
    pub fn effective_thickness_px(&self, min_dim: f32) -> f32 {
        if let Some(t) = self.thickness {
            t.clamp(0.01, 0.2) * (min_dim * 0.5)
        } else {
            self.glow_thickness
        }
    }

    /// Effective glow spread / diffusion factor.
    pub fn effective_glow_spread(&self) -> f32 {
        if let Some(spread) = self.glow_spread {
            (spread.clamp(0.01, 0.5) * 2.0).clamp(0.02, 1.0)
        } else {
            self.glow_diffusion
        }
    }

    /// Full path to the configuration file.
    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    /// Load the configuration from `~/.config/vibe/config.toml`.
    ///
    /// If the file does not exist a default configuration is written and returned.
    pub fn load() -> Result<Self> {
        let path = Self::config_path();

        if !path.exists() {
            let cfg = Self::default();
            cfg.save().context("writing default config")?;
            return Ok(cfg);
        }

        let text = fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;

        let cfg: Self = toml::from_str(&text)
            .with_context(|| format!("parsing {}", path.display()))?;

        Ok(cfg)
    }

    /// Persist the current configuration to `~/.config/vibe/config.toml`.
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }

        let text = toml::to_string_pretty(self)
            .context("serializing config")?;

        fs::write(&path, text)
            .with_context(|| format!("writing {}", path.display()))?;

        log::info!("config saved to {}", path.display());
        Ok(())
    }
}

/// Parse a `#RRGGBB` or `RRGGBB` hex string into normalized `[r, g, b]` floats.
pub fn parse_hex_rgb(hex: &str) -> Option<[f32; 3]> {
    let clean = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if clean.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()? as f32 / 255.0;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()? as f32 / 255.0;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()? as f32 / 255.0;
    Some([r, g, b])
}

/// Fallback `$HOME` when `directories` cannot determine project dirs.
fn dirs_fallback_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

// ── Config file watcher ──────────────────────────────────────────────

/// Watches `~/.config/vibe/config.toml` for modifications and invokes a
/// callback with the freshly-loaded [`VibConfig`] whenever the file changes.
pub struct ConfigWatcher {
    /// Hold the watcher so it is not dropped (which would stop watching).
    _watcher: RecommendedWatcher,
    /// Handle to the background thread that dispatches callbacks.
    _thread: thread::JoinHandle<()>,
}

impl ConfigWatcher {
    /// Start watching the config file.
    ///
    /// `on_change` is called on a **background thread** every time the
    /// configuration file is modified on disk.
    pub fn start<F>(on_change: F) -> Result<Self>
    where
        F: Fn(VibConfig) + Send + 'static,
    {
        let config_path = VibConfig::config_path();
        let watch_dir = config_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));

        // Ensure the directory exists so the watcher has something to watch.
        fs::create_dir_all(&watch_dir)
            .with_context(|| format!("creating config dir {}", watch_dir.display()))?;

        let (tx, rx) = mpsc::channel::<()>();

        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res {
                // Only react to content modifications / creation.
                if matches!(
                    event.kind,
                    EventKind::Modify(notify::event::ModifyKind::Data(_))
                        | EventKind::Create(_)
                ) {
                    let _ = tx.send(());
                }
            }
        })
        .context("creating fs watcher")?;

        watcher
            .watch(&watch_dir, RecursiveMode::NonRecursive)
            .with_context(|| format!("watching {}", watch_dir.display()))?;

        let config_path_clone = config_path.clone();
        let handle = thread::Builder::new()
            .name("config-watcher".into())
            .spawn(move || {
                for () in &rx {
                    // Coalesce rapid successive writes by draining the channel.
                    while rx.try_recv().is_ok() {}

                    match VibConfig::load() {
                        Ok(cfg) => {
                            log::info!("config reloaded from {}", config_path_clone.display());
                            on_change(cfg);
                        }
                        Err(e) => {
                            log::warn!("failed to reload config: {e:#}");
                        }
                    }
                }
            })
            .context("spawning config watcher thread")?;

        Ok(Self {
            _watcher: watcher,
            _thread: handle,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_rgb_colors() {
        let c = parse_hex_rgb("#FF8000").expect("valid hex");
        assert!((c[0] - 1.0).abs() < 1e-3);
        assert!((c[1] - 128.0 / 255.0).abs() < 1e-3);
        assert!((c[2] - 0.0).abs() < 1e-3);
        assert!(parse_hex_rgb("invalid").is_none());
    }

    #[test]
    fn deserializes_lumn_config_fields() {
        let toml_str = r##"
            mode = "static"
            override_colors = ["#112233", "#AABBCC"]
            thickness = 0.08
            glow_spread = 0.25
            corner_radius = 24.0
            target_monitor = "eDP-1"
        "##;
        let cfg: VibConfig = toml::from_str(toml_str).expect("valid toml");
        assert!(cfg.is_static_mode());
        assert_eq!(cfg.target_monitor, "eDP-1");
        assert_eq!(cfg.corner_radius, 24.0);
        assert!(cfg.resolved_override_colors().is_some());
    }
}
