import { Variable } from "astal";
import { Gdk } from "astal/gtk4";
import app from "astal/gtk4/app";
import Tray from "gi://AstalTray";
import { albumColorsService } from "./services/AlbumColors.ts";
import { audioSyncService } from "./services/AudioSync.ts";
import { configService, type LumnConfig } from "./services/Config.ts";
import { cssBridge } from "./services/CssBridge.ts";
import RimGlow from "./widget/RimGlow.tsx";
import SettingsWindow, { SETTINGS_WINDOW_NAME } from "./widget/SettingsWindow.tsx";
import style from "./style.css";

function getMonitors(): { monitor: any; connector: string }[] {
  const display = Gdk.Display.get_default();
  if (!display) return [];

  const list = display.get_monitors();
  const result: { monitor: any; connector: string }[] = [];
  for (let i = 0; i < list.get_n_items(); i++) {
    const monitor = list.get_item(i);
    if (!monitor) continue;
    const connector = monitor.get_connector() ?? `monitor-${i}`;
    result.push({ monitor, connector });
  }
  return result;
}

app.start({
  instanceName: "lumn",
  css: style,
  requestHandler(request: string, res: (response: string) => void) {
    if (request === "settings" || request === "toggle-settings") {
      app.toggle_window(SETTINGS_WINDOW_NAME);
      res("ok");
      return;
    }
    if (request === "toggle-mode") {
      const next = configService.state.get().mode === "music_sync" ? "static" : "music_sync";
      configService.update({ mode: next });
      res(next);
      return;
    }
    res("unknown command");
  },
  main() {
    const monitors = getMonitors();
    const overlayWindows = new Map<string, any>();

    const syncOverlays = (cfg: LumnConfig) => {
      for (const { monitor, connector } of monitors) {
        const shouldShow =
          cfg.targetMonitor === "all" ||
          cfg.targetMonitor.toLowerCase() === connector.toLowerCase();

        let win = overlayWindows.get(connector);
        if (shouldShow && !win) {
          win = RimGlow({ gdkmonitor: monitor, connector });
          overlayWindows.set(connector, win);
        }
        if (win) {
          win.visible = shouldShow;
        }
      }
    };

    // Reactively update CSS glow whenever config, album art, bass, or playback state changes
    const renderState = Variable.derive(
      [
        configService.state,
        albumColorsService.colors,
        audioSyncService.bassLevel,
        albumColorsService.isPlaying,
      ],
      (config, albumColors, bassLevel, isPlaying) => ({
        config,
        albumColors,
        bassLevel,
        isPlaying,
      }),
    );

    const applyNow = () => {
      const state = renderState.get();
      syncOverlays(state.config);
      cssBridge.apply(state);
    };

    renderState.subscribe(applyNow);
    applyNow();

    // Initialize floating settings popover (toggled via `ags request toggle-settings` or tray)
    SettingsWindow(monitors.map((m) => m.connector));

    // Monitor tray service availability (AGS v2 tray / status integration)
    try {
      Tray.get_default();
    } catch {
      // Optional if StatusNotifierWatcher is not running
    }
  },
});
