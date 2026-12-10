mod audio;
mod config;
mod mpris_colors;
mod wayland_layer;

use std::sync::{atomic::AtomicBool, Arc, Mutex};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder,
};

use crate::config::LumnConfig;
use crate::mpris_colors::TrackColorsPayload;

pub struct AppState {
    pub config: Mutex<LumnConfig>,
    pub track: Arc<Mutex<TrackColorsPayload>>,
    pub running: Arc<AtomicBool>,
}

#[tauri::command]
fn get_config(state: State<AppState>) -> LumnConfig {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
fn update_config(app: AppHandle, state: State<AppState>, patch: LumnConfig) -> LumnConfig {
    let next = patch.sanitized();
    {
        let mut guard = state.config.lock().unwrap();
        *guard = next.clone();
    }
    if let Err(e) = next.save() {
        log::warn!("Failed to save config: {e:#}");
    }
    wayland_layer::reconcile_overlays(&app, &next);
    let _ = app.emit("config-updated", &next);
    next
}

#[tauri::command]
fn list_monitors(app: AppHandle) -> Vec<String> {
    wayland_layer::list_monitor_names(&app)
}

#[tauri::command]
fn get_track_state(state: State<AppState>) -> TrackColorsPayload {
    state.track.lock().unwrap().clone()
}

fn toggle_settings_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.set_focus();
        }
        return;
    }

    if let Ok(win) = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .title("Lumn Settings")
        .inner_size(360.0, 520.0)
        .resizable(false)
        .transparent(true)
        .decorations(false)
        .build()
    {
        let win_clone = win.clone();
        win.on_window_event(move |ev| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = ev {
                api.prevent_close();
                let _ = win_clone.hide();
            }
        });
    }
}

pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let initial_cfg = LumnConfig::load().unwrap_or_default();
    let track_state = Arc::new(Mutex::new(TrackColorsPayload::default()));
    let running = Arc::new(AtomicBool::new(true));

    tauri::Builder::default()
        .manage(AppState {
            config: Mutex::new(initial_cfg.clone()),
            track: track_state.clone(),
            running: running.clone(),
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            update_config,
            list_monitors,
            get_track_state
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // System tray menu
            let settings_item = MenuItem::with_id(&handle, "settings", "Settings", true, None::<&str>)?;
            let toggle_mode = MenuItem::with_id(&handle, "toggle_mode", "Toggle Music Sync / Static", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(&handle, "quit", "Quit Lumn", true, None::<&str>)?;
            let menu = Menu::with_items(&handle, &[&settings_item, &toggle_mode, &quit_item])?;

            if let Some(icon) = app.default_window_icon().cloned() {
                TrayIconBuilder::new()
                    .icon(icon)
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "settings" => toggle_settings_window(app),
                        "toggle_mode" => {
                            let state = app.state::<AppState>();
                            let next = {
                                let mut guard = state.config.lock().unwrap();
                                guard.mode = if guard.mode == "music_sync" {
                                    "static".into()
                                } else {
                                    "music_sync".into()
                                };
                                guard.clone()
                            };
                            let _ = next.save();
                            let _ = app.emit("config-updated", &next);
                        }
                        "quit" => {
                            let state = app.state::<AppState>();
                            state.running.store(false, std::sync::atomic::Ordering::Relaxed);
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            toggle_settings_window(tray.app_handle());
                        }
                    })
                    .build(&handle)?;
            }

            // Spawn click-through Wayland layer-shell overlays
            wayland_layer::reconcile_overlays(&handle, &initial_cfg);

            // Start PipeWire sink-monitor audio beat detector & MPRIS color watcher
            audio::spawn_audio_monitor(handle.clone(), running.clone());
            mpris_colors::spawn_mpris_watcher(handle, track_state);

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Lumn Tauri application");
}
