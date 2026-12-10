use std::collections::HashSet;

use gtk::cairo;
use gtk::gdk;
use gtk::prelude::*;
use gtk_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::config::LumnConfig;

/// Convert a Tauri WebviewWindow into a fullscreen click-through Wayland layer-shell overlay.
pub fn configure_overlay_layer(window: &WebviewWindow, monitor_index: Option<usize>) {
    let Ok(gtk_win) = window.gtk_window() else {
        log::warn!("Could not access underlying GtkApplicationWindow");
        return;
    };

    gtk_win.set_app_paintable(true);
    if let Some(visual) = gtk_win.screen().and_then(|s| s.rgba_visual()) {
        gtk_win.set_visual(Some(&visual));
    }

    gtk_win.init_layer_shell();
    gtk_win.set_layer(Layer::Overlay);
    gtk_win.set_exclusive_zone(-1);
    gtk_win.set_keyboard_mode(KeyboardMode::None);
    gtk_win.set_namespace("lumn-overlay");
    gtk_win.set_anchor(Edge::Top, true);
    gtk_win.set_anchor(Edge::Bottom, true);
    gtk_win.set_anchor(Edge::Left, true);
    gtk_win.set_anchor(Edge::Right, true);

    if let Some(idx) = monitor_index {
        if let Some(display) = gdk::Display::default() {
            if let Some(mon) = display.monitor(idx as i32) {
                gtk_win.set_monitor(&mon);
            }
        }
    }

    let _ = window.set_ignore_cursor_events(true);

    let set_empty_input = |w: &gtk::ApplicationWindow| {
        if let Some(gdk_win) = w.window() {
            let empty_region = cairo::Region::create();
            gdk_win.input_shape_combine_region(&empty_region, 0, 0);
        }
    };

    if gtk_win.is_realized() {
        set_empty_input(&gtk_win);
    }
    gtk_win.connect_realize(move |w| {
        set_empty_input(w);
    });
}

/// Return human-readable monitor names from Tauri's available_monitors().
pub fn list_monitor_names(app: &AppHandle) -> Vec<String> {
    let Ok(monitors) = app.available_monitors() else {
        return Vec::new();
    };
    monitors
        .into_iter()
        .enumerate()
        .map(|(idx, m)| {
            m.name()
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("monitor-{idx}"))
        })
        .collect()
}

/// Spawn or show/hide per-monitor overlay windows according to `config.target_monitor`.
pub fn reconcile_overlays(app: &AppHandle, config: &LumnConfig) {
    let monitors = match app.available_monitors() {
        Ok(m) if !m.is_empty() => m,
        _ => {
            ensure_overlay_window(app, "overlay-0", None, true);
            return;
        }
    };

    let target = config.target_monitor.trim();
    let mut active_labels = HashSet::new();

    for (idx, mon) in monitors.iter().enumerate() {
        let mon_name = mon
            .name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("monitor-{idx}"));
        let label = format!("overlay-{idx}");
        let should_show = target.eq_ignore_ascii_case("all")
            || mon_name.eq_ignore_ascii_case(target);

        if should_show {
            active_labels.insert(label.clone());
        }
        ensure_overlay_window(app, &label, Some(idx), should_show);
    }

    // Hide any stale overlay windows beyond current monitor count
    for (label, win) in app.webview_windows() {
        if label.starts_with("overlay-") && !active_labels.contains(&label) {
            let _ = win.hide();
        }
    }
}

fn ensure_overlay_window(
    app: &AppHandle,
    label: &str,
    monitor_index: Option<usize>,
    show: bool,
) {
    if let Some(existing) = app.get_webview_window(label) {
        if show {
            let _ = existing.show();
        } else {
            let _ = existing.hide();
        }
        return;
    }

    if !show {
        return;
    }

    let Ok(win) = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("Lumn Overlay")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .resizable(false)
        .always_on_top(true)
        .visible(true)
        .build()
    else {
        log::error!("Failed to build overlay window {label}");
        return;
    };

    configure_overlay_layer(&win, monitor_index);
}
