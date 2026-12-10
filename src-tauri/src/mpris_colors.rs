use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::time::sleep;
use zbus::connection::Connection;
use zbus::zvariant::{OwnedValue, Value};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackColorsPayload {
    pub primary: String,
    pub secondary: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
}

impl Default for TrackColorsPayload {
    fn default() -> Self {
        Self {
            primary: "#38bdf8".to_string(),
            secondary: "#a855f7".to_string(),
            playing: false,
            title: String::new(),
            artist: String::new(),
        }
    }
}

#[zbus::proxy(
    interface = "org.mpris.MediaPlayer2.Player",
    default_path = "/org/mpris/MediaPlayer2"
)]
trait MediaPlayer2Player {
    #[zbus(property)]
    fn playback_status(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn metadata(&self) -> zbus::Result<HashMap<String, OwnedValue>>;
}

fn extract_string(v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => {
            let t = s.as_str().trim();
            if t.is_empty() { None } else { Some(t.to_string()) }
        }
        Value::Value(inner) => extract_string(inner),
        Value::Array(arr) => {
            let parts: Vec<String> = arr.iter().filter_map(extract_string).collect();
            if parts.is_empty() { None } else { Some(parts.join(", ")) }
        }
        _ => None,
    }
}

fn vibrancy_score(r: u8, g: u8, b: u8) -> f32 {
    let rn = r as f32 / 255.0;
    let gn = g as f32 / 255.0;
    let bn = b as f32 / 255.0;
    let max = rn.max(gn).max(bn);
    let min = rn.min(gn).min(bn);
    let sat = if max > 1e-5 { (max - min) / max } else { 0.0 };

    if max < 0.16 || sat < 0.2 || (max > 0.94 && sat < 0.28) {
        return 0.0;
    }
    let lum_weight = (1.0 - (max - 0.65).abs() * 0.55).max(0.2);
    sat * lum_weight
}

fn rgb_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn extract_vibrant_pair(bytes: &[u8]) -> Result<(String, String)> {
    let img = image::load_from_memory(bytes).context("decoding album art")?;
    let rgb = img.thumbnail(128, 128).to_rgb8();
    let palette = color_thief::get_palette(rgb.as_raw(), color_thief::ColorFormat::Rgb, 10, 8)
        .map_err(|e| anyhow::anyhow!("color-thief error: {e:?}"))?;

    if palette.is_empty() {
        return Ok(("#38bdf8".into(), "#a855f7".into()));
    }

    let mut ranked: Vec<(u8, u8, u8, f32)> = palette
        .into_iter()
        .map(|c| (c.r, c.g, c.b, vibrancy_score(c.r, c.g, c.b)))
        .collect();
    ranked.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));

    let p = ranked[0];
    if p.3 == 0.0 {
        return Ok(("#38bdf8".into(), "#a855f7".into()));
    }

    let sec = ranked
        .iter()
        .skip(1)
        .find(|c| {
            c.3 > 0.05
                && ((c.0 as i32 - p.0 as i32).abs()
                    + (c.1 as i32 - p.1 as i32).abs()
                    + (c.2 as i32 - p.2 as i32).abs())
                    > 80
        })
        .copied()
        .unwrap_or_else(|| {
            ranked.get(1).copied().unwrap_or((
                (p.0 as f32 * 0.7 + 55.0).min(255.0) as u8,
                (p.1 as f32 * 0.5 + 75.0).min(255.0) as u8,
                (p.2 as f32 * 0.9 + 25.0).min(255.0) as u8,
                0.5,
            ))
        });

    Ok((rgb_hex(p.0, p.1, p.2), rgb_hex(sec.0, sec.1, sec.2)))
}

async fn load_art_bytes(uri: &str) -> Result<Vec<u8>> {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        let resp = reqwest::Client::builder()
            .timeout(Duration::from_secs(4))
            .build()?
            .get(uri)
            .send()
            .await?;
        return Ok(resp.bytes().await?.to_vec());
    }
    let path = uri.strip_prefix("file://").unwrap_or(uri);
    let decoded = percent_decode(path);
    Ok(std::fs::read(Path::new(&decoded))?)
}

fn percent_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if hex.len() == 2 {
                if let Ok(b) = u8::from_str_radix(&hex, 16) {
                    out.push(b as char);
                    continue;
                }
            }
            out.push('%');
            out.push_str(&hex);
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn spawn_mpris_watcher(app: AppHandle, shared_state: Arc<Mutex<TrackColorsPayload>>) {
    tauri::async_runtime::spawn(async move {
        let Ok(conn) = Connection::session().await else {
            log::warn!("Could not connect to D-Bus session bus for MPRIS");
            return;
        };

        let mut last_art = String::new();
        let mut last_playing = false;
        let mut last_title = String::new();

        loop {
            if let Ok(Some((playing, title, artist, art_url))) = poll_best_player(&conn).await {
                let art_changed = !art_url.is_empty() && art_url != last_art;
                if art_changed {
                    last_art = art_url.clone();
                    if let Ok(bytes) = load_art_bytes(&art_url).await {
                        if let Ok((primary, secondary)) = extract_vibrant_pair(&bytes) {
                            let mut guard = shared_state.lock().unwrap();
                            guard.primary = primary;
                            guard.secondary = secondary;
                        }
                    }
                }

                if art_changed || playing != last_playing || title != last_title {
                    last_playing = playing;
                    last_title = title.clone();
                    let payload = {
                        let mut guard = shared_state.lock().unwrap();
                        guard.playing = playing;
                        guard.title = title;
                        guard.artist = artist;
                        guard.clone()
                    };
                    let _ = app.emit("track-colors", payload);
                }
            } else if last_playing {
                last_playing = false;
                let payload = {
                    let mut guard = shared_state.lock().unwrap();
                    guard.playing = false;
                    guard.clone()
                };
                let _ = app.emit("track-colors", payload);
            }

            sleep(Duration::from_millis(500)).await;
        }
    });
}

async fn poll_best_player(conn: &Connection) -> Result<Option<(bool, String, String, String)>> {
    let reply = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )
        .await?;

    let names: Vec<String> = reply.body().deserialize()?;
    let mut best: Option<(u8, bool, String, String, String)> = None;

    for bus_name in names.into_iter().filter(|n| n.starts_with("org.mpris.MediaPlayer2.")) {
        let Ok(builder) = MediaPlayer2PlayerProxy::builder(conn)
            .destination(bus_name.as_str())
            .and_then(|b| b.path("/org/mpris/MediaPlayer2"))
        else {
            continue;
        };
        let Ok(proxy) = builder.build().await else {
            continue;
        };

        let status = proxy.playback_status().await.unwrap_or_default();
        let playing = status.eq_ignore_ascii_case("Playing");
        let paused = status.eq_ignore_ascii_case("Paused");
        let meta = proxy.metadata().await.unwrap_or_default();

        let title = meta
            .get("xesam:title")
            .and_then(|v| extract_string(v))
            .unwrap_or_default();
        let artist = meta
            .get("xesam:artist")
            .and_then(|v| extract_string(v))
            .unwrap_or_default();
        let art_url = meta
            .get("mpris:artUrl")
            .and_then(|v| extract_string(v))
            .unwrap_or_default();

        let rank = if playing && !title.is_empty() {
            0
        } else if playing {
            1
        } else if paused && !title.is_empty() {
            2
        } else {
            3
        };

        if best.as_ref().is_none_or(|b| rank < b.0) {
            best = Some((rank, playing, title, artist, art_url));
        }
    }

    Ok(best.map(|(_, p, t, a, art)| (p, t, a, art)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_muddy_grays_and_blacks() {
        assert_eq!(vibrancy_score(10, 10, 10), 0.0);
        assert_eq!(vibrancy_score(120, 120, 120), 0.0);
        assert!(vibrancy_score(235, 64, 155) > 0.4);
    }
}
