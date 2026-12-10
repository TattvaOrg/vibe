import { Astal, Gdk, Gtk } from "ags/gtk4";
import app from "ags/gtk4/app";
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
              label={albumColorsService.nowPlaying((n) =>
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
            $={(sw: any) => {
              sw.connect("notify::active", () => {
                configService.update({ mode: sw.active ? "music_sync" : "static" });
              });
            }}
          />
        </box>

        {/* Override Album Colors */}
        <box orientation={Gtk.Orientation.HORIZONTAL} spacing={12} cssClasses={["lumn-row"]}>
          <label label="Custom Colors" xalign={0} hexpand />
          <switch
            active={cfg.overrideColors}
            $={(sw: any) => {
              sw.connect("notify::active", () => {
                configService.update({ overrideColors: sw.active });
              });
            }}
          />
        </box>

        {/* Color Pickers */}
        <box
          orientation={Gtk.Orientation.HORIZONTAL}
          spacing={12}
          visible={configService.state((c: LumnConfig) => c.overrideColors)}
          cssClasses={["lumn-row"]}
          $={(box: any) => {
            const pBtn = new Gtk.ColorDialogButton({
              dialog: new Gtk.ColorDialog(),
              rgba: parseHexToRgba(cfg.primaryColor),
            });
            pBtn.connect("notify::rgba", () => {
              configService.update({ primaryColor: rgbaToHex(pBtn.rgba) });
            });

            const sBtn = new Gtk.ColorDialogButton({
              dialog: new Gtk.ColorDialog(),
              rgba: parseHexToRgba(cfg.secondaryColor),
            });
            sBtn.connect("notify::rgba", () => {
              configService.update({ secondaryColor: rgbaToHex(sBtn.rgba) });
            });

            box.append(pBtn);
            box.append(sBtn);
          }}
        >
          <label label="Primary / Secondary" xalign={0} hexpand />
        </box>

        {/* Glow Thickness */}
        <box orientation={Gtk.Orientation.VERTICAL} spacing={4} cssClasses={["lumn-slider-group"]}>
          <box orientation={Gtk.Orientation.HORIZONTAL}>
            <label label="Rim Thickness" xalign={0} hexpand />
            <label
              label={configService.state((c: LumnConfig) => `${Math.round(c.thickness)}px`)}
              cssClasses={["lumn-value"]}
            />
          </box>
          <slider
            min={6}
            max={90}
            value={cfg.thickness}
            onChangeValue={(_s: any, _type: any, val: number) => {
              configService.update({ thickness: val });
              return false;
            }}
          />
        </box>

        {/* Glow Spread */}
        <box orientation={Gtk.Orientation.VERTICAL} spacing={4} cssClasses={["lumn-slider-group"]}>
          <box orientation={Gtk.Orientation.HORIZONTAL}>
            <label label="Glow Spread" xalign={0} hexpand />
            <label
              label={configService.state((c: LumnConfig) => `${Math.round(c.glowSpread)}px`)}
              cssClasses={["lumn-value"]}
            />
          </box>
          <slider
            min={20}
            max={260}
            value={cfg.glowSpread}
            onChangeValue={(_s: any, _type: any, val: number) => {
              configService.update({ glowSpread: val });
              return false;
            }}
          />
        </box>

        {/* Corner Radius */}
        <box orientation={Gtk.Orientation.VERTICAL} spacing={4} cssClasses={["lumn-slider-group"]}>
          <box orientation={Gtk.Orientation.HORIZONTAL}>
            <label label="Corner Radius" xalign={0} hexpand />
            <label
              label={configService.state((c: LumnConfig) => `${Math.round(c.cornerRadius)}px`)}
              cssClasses={["lumn-value"]}
            />
          </box>
          <slider
            min={0}
            max={48}
            value={cfg.cornerRadius}
            onChangeValue={(_s: any, _type: any, val: number) => {
              configService.update({ cornerRadius: val });
              return false;
            }}
          />
        </box>

        {/* Monitor Selector */}
        <box
          orientation={Gtk.Orientation.HORIZONTAL}
          spacing={12}
          cssClasses={["lumn-row"]}
          $={(box: any) => {
            const dd = new Gtk.DropDown({
              model: new Gtk.StringList(monitorOptions),
              selected: Math.max(0, monitorOptions.indexOf(cfg.targetMonitor)),
            });
            dd.connect("notify::selected", () => {
              const chosen = monitorOptions[dd.selected] ?? "all";
              configService.update({ targetMonitor: chosen });
            });
            box.append(dd);
          }}
        >
          <label label="Target Monitor" xalign={0} hexpand />
        </box>
      </box>
    </window>
  );
}
