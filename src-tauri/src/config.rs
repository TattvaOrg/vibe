use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LumnConfig {
    pub mode: String, // "music_sync" | "static"
    pub override_colors: bool,
    pub primary_color: String,
    pub secondary_color: String,
    pub thickness: f32,
    pub glow_spread: f32,
    pub opacity: f32,
    pub corner_radius: f32,
    pub target_monitor: String, // "all" or monitor name
}

impl Default for LumnConfig {
    fn default() -> Self {
        Self {
            mode: "music_sync".to_string(),
            override_colors: false,
            primary_color: "#38bdf8".to_string(),
            secondary_color: "#a855f7".to_string(),
            thickness: 22.0,
            glow_spread: 96.0,
            opacity: 0.85,
            corner_radius: 20.0,
            target_monitor: "all".to_string(),
        }
    }
}

impl LumnConfig {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
        base.join("lumn-tauri").join("config.json")
    }

    pub fn sanitized(mut self) -> Self {
        if self.mode != "static" {
            self.mode = "music_sync".to_string();
        }
        self.thickness = self.thickness.clamp(6.0, 90.0);
        self.glow_spread = self.glow_spread.clamp(20.0, 260.0);
        self.opacity = self.opacity.clamp(0.1, 1.0);
        self.corner_radius = self.corner_radius.clamp(0.0, 48.0);
        if self.target_monitor.trim().is_empty() {
            self.target_monitor = "all".to_string();
        }
        self
    }

    pub fn load() -> Result<Self> {
        let path = Self::config_path();
        if !path.exists() {
            let cfg = Self::default();
            cfg.save()?;
            return Ok(cfg);
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        let parsed: Self = serde_json::from_str(&raw)
            .with_context(|| format!("parsing {}", path.display()))?;
        Ok(parsed.sanitized())
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_and_defaults_config() {
        let cfg = LumnConfig {
            mode: "invalid".into(),
            thickness: 999.0,
            glow_spread: 1.0,
            opacity: 5.0,
            corner_radius: -10.0,
            target_monitor: "  ".into(),
            ..Default::default()
        }
        .sanitized();

        assert_eq!(cfg.mode, "music_sync");
        assert_eq!(cfg.thickness, 90.0);
        assert_eq!(cfg.glow_spread, 20.0);
        assert_eq!(cfg.opacity, 1.0);
        assert_eq!(cfg.corner_radius, 0.0);
        assert_eq!(cfg.target_monitor, "all");
    }
}
