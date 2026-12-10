import { bind } from "astal";
import { Astal, Gdk, Gtk } from "astal/gtk4";
import app from "astal/gtk4/app";
import { albumColorsService } from "../services/AlbumColors.ts";
import { configService, type LumnConfig } from "../services/Config.ts";

export const SETTINGS_WINDOW_NAME = "lumn-settings";

function parseHexToRgba(hex: string): InstanceType<typeof Gdk.RGBA> {
  const rgba = new Gdk.RGBA();
  rgba.parse(hex);
  return rgba;
}

function rgbaToHex(rgba: { red: number; green: number; blue: number }): string {
  const toHex = (v: number) =>
    Math.max(0, Math.min(255, Math.round(v * 255)))
      .toString(16)
      .padStart(2, "0");
  return `#${toHex(rgba.red)}${toHex(rgba.green)}${toHex(rgba.blue)}`;
}

export default function SettingsWindow(connectors: string[]) {
  const monitorOptions = ["all", ...connectors];
  const cfg = configService.state.get();

  return (
    <window
      name={SETTINGS_WINDOW_NAME}
      cssClasses={["lumn-settings-window"]}
      application={app}
      layer={Astal.Layer.TOP}
      anchor={Astal.WindowAnchor.TOP | Astal.WindowAnchor.RIGHT}
      keymode={Astal.Keymode.ON_DEMAND}
      visible={false}
    >
      <box orientation={Gtk.Orientation.VERTICAL} spacing={14} cssClasses={["lumn-settings-card"]}>
        {/* Header */}
        <box orientation={Gtk.Orientation.HORIZONTAL} spacing={8}>
          <box orientation={Gtk.Orientation.VERTICAL} hexpand>
            <label label="Lumn" xalign={0} cssClasses={["lumn-title"]} />
            <label
              label={bind(albumColorsService.nowPlaying).as((n) =>
                n.title ? `${n.title}${n.artist ? ` — ${n.artist}` : ""}` : "Ambient Rim Lighting",
              )}
              xalign={0}
              ellipsize={3}
              cssClasses={["lumn-subtitle"]}
            />
          </box>
          <button
            label="Close"
            cssClasses={["lumn-close-btn"]}
            onClicked={() => app.toggle_window(SETTINGS_WINDOW_NAME)}
          />
        </box>

        {/* Mode Toggle */}
        <box orientation={Gtk.Orientation.HORIZONTAL} spacing={12} cssClasses={["lumn-row"]}>
          <label label="Music Sync Mode" xalign={0} hexpand />
          <switch
            active={cfg.mode === "music_sync"}
            onNotifyActive={(sw: any) =>
              configService.update({ mode: sw.active ? "music_sync" : "static" })
            }
          />
        </box>

        {/* Override Album Colors */}
        <box orientation={Gtk.Orientation.HORIZONTAL} spacing={12} cssClasses={["lumn-row"]}>
          <label label="Custom Colors" xalign={0} hexpand />
          <switch
            active={cfg.overrideColors}
            onNotifyActive={(sw: any) =>
              configService.update({ overrideColors: sw.active })
            }
          />
        </box>

        {/* Color Pickers */}
        <box
          orientation={Gtk.Orientation.HORIZONTAL}
          spacing={12}
          visible={bind(configService.state).as((c: LumnConfig) => c.overrideColors)}
          cssClasses={["lumn-row"]}
        >
          <label label="Primary" xalign={0} />
          <Gtk.ColorDialogButton
            dialog={new Gtk.ColorDialog()}
            rgba={parseHexToRgba(cfg.primaryColor)}
            onNotifyRgba={(btn: any) =>
              configService.update({ primaryColor: rgbaToHex(btn.rgba) })
            }
          />
          <box hexpand />
          <label label="Secondary" xalign={0} />
          <Gtk.ColorDialogButton
            dialog={new Gtk.ColorDialog()}
            rgba={parseHexToRgba(cfg.secondaryColor)}
            onNotifyRgba={(btn: any) =>
              configService.update({ secondaryColor: rgbaToHex(btn.rgba) })
            }
          />
        </box>

        {/* Glow Thickness */}
        <box orientation={Gtk.Orientation.VERTICAL} spacing={4} cssClasses={["lumn-slider-group"]}>
          <box orientation={Gtk.Orientation.HORIZONTAL}>
            <label label="Rim Thickness" xalign={0} hexpand />
            <label
              label={bind(configService.state).as((c: LumnConfig) => `${Math.round(c.thickness)}px`)}
              cssClasses={["lumn-value"]}
            />
          </box>
          <slider
            min={6}
            max={90}
            value={cfg.thickness}
            onDragged={(s: any) => configService.update({ thickness: s.value })}
          />
        </box>

        {/* Glow Spread */}
        <box orientation={Gtk.Orientation.VERTICAL} spacing={4} cssClasses={["lumn-slider-group"]}>
          <box orientation={Gtk.Orientation.HORIZONTAL}>
            <label label="Glow Spread" xalign={0} hexpand />
            <label
              label={bind(configService.state).as((c: LumnConfig) => `${Math.round(c.glowSpread)}px`)}
              cssClasses={["lumn-value"]}
            />
          </box>
          <slider
            min={20}
            max={260}
            value={cfg.glowSpread}
            onDragged={(s: any) => configService.update({ glowSpread: s.value })}
          />
        </box>

        {/* Corner Radius */}
        <box orientation={Gtk.Orientation.VERTICAL} spacing={4} cssClasses={["lumn-slider-group"]}>
          <box orientation={Gtk.Orientation.HORIZONTAL}>
            <label label="Corner Radius" xalign={0} hexpand />
            <label
              label={bind(configService.state).as((c: LumnConfig) => `${Math.round(c.cornerRadius)}px`)}
              cssClasses={["lumn-value"]}
            />
          </box>
          <slider
            min={0}
            max={48}
            value={cfg.cornerRadius}
            onDragged={(s: any) => configService.update({ cornerRadius: s.value })}
          />
        </box>

        {/* Monitor Selector */}
        <box orientation={Gtk.Orientation.HORIZONTAL} spacing={12} cssClasses={["lumn-row"]}>
          <label label="Target Monitor" xalign={0} hexpand />
          <Gtk.DropDown
            model={Gtk.StringList.new(monitorOptions)}
            selected={Math.max(0, monitorOptions.indexOf(cfg.targetMonitor))}
            onNotifySelected={(dd: any) => {
              const chosen = monitorOptions[dd.selected] ?? "all";
              configService.update({ targetMonitor: chosen });
            }}
          />
        </box>
      </box>
    </window>
  );
}
