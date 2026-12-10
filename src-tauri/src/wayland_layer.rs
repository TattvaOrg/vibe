use std::collections::HashSet;
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};

use gtk::cairo;
use gtk::gdk;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::config::LumnConfig;

#[link(name = "gtk-layer-shell")]
extern "C" {
    fn gtk_layer_init_for_window(window: *mut c_void);
    fn gtk_layer_set_layer(window: *mut c_void, layer: c_int);
    fn gtk_layer_set_anchor(window: *mut c_void, edge: c_int, anchor_to_edge: c_int);
    fn gtk_layer_set_exclusive_zone(window: *mut c_void, exclusive_zone: c_int);
    fn gtk_layer_set_keyboard_mode(window: *mut c_void, mode: c_int);
    fn gtk_layer_set_namespace(window: *mut c_void, name_space: *const c_char);
    fn gtk_layer_set_monitor(window: *mut c_void, monitor: *mut c_void);
}

const LAYER_OVERLAY: c_int = 3;
const EDGE_LEFT: c_int = 0;
const EDGE_RIGHT: c_int = 1;
const EDGE_TOP: c_int = 2;
const EDGE_BOTTOM: c_int = 3;
const KEYBOARD_MODE_NONE: c_int = 0;

/// Convert a Tauri WebviewWindow into a fullscreen click-through Wayland layer-shell overlay.
pub fn configure_overlay_layer(window: &WebviewWindow, monitor_index: Option<usize>) {
    let Ok(gtk_win) = window.gtk_window() else {
        log::warn!("Could not access underlying GtkApplicationWindow");
        return;
    };

    gtk_win.set_app_paintable(true);
    if let Some(visual) =
        gtk::prelude::GtkWindowExt::screen(&gtk_win).and_then(|s| s.rgba_visual())
    {
        gtk_win.set_visual(Some(&visual));
    }

    let gtk_window_ptr = gtk_win.upcast_ref::<gtk::Window>().to_glib_none().0 as *mut c_void;
    let ns = CString::new("lumn-overlay").expect("valid CString");

    unsafe {
        gtk_layer_init_for_window(gtk_window_ptr);
        gtk_layer_set_layer(gtk_window_ptr, LAYER_OVERLAY);
        gtk_layer_set_exclusive_zone(gtk_window_ptr, -1);
        gtk_layer_set_keyboard_mode(gtk_window_ptr, KEYBOARD_MODE_NONE);
        gtk_layer_set_namespace(gtk_window_ptr, ns.as_ptr());
        gtk_layer_set_anchor(gtk_window_ptr, EDGE_TOP, 1);
        gtk_layer_set_anchor(gtk_window_ptr, EDGE_BOTTOM, 1);
        gtk_layer_set_anchor(gtk_window_ptr, EDGE_LEFT, 1);
        gtk_layer_set_anchor(gtk_window_ptr, EDGE_RIGHT, 1);

        if let Some(idx) = monitor_index {
            if let Some(display) = gdk::Display::default() {
                if let Some(mon) = display.monitor(idx as i32) {
                    let mon_ptr = mon.to_glib_none().0 as *mut c_void;
                    gtk_layer_set_monitor(gtk_window_ptr, mon_ptr);
                }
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
