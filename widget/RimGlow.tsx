import { Astal, type GdkMonitor } from "astal/gtk4";
import app from "astal/gtk4/app";
import Cairo from "gi://cairo";

export interface RimGlowProps {
  gdkmonitor: GdkMonitor;
  connector: string;
}

export default function RimGlow({ gdkmonitor, connector }: RimGlowProps) {
  return (
    <window
      name={`lumn-rim-${connector}`}
      cssClasses={["lumn-overlay"]}
      application={app}
      gdkmonitor={gdkmonitor}
      exclusivity={Astal.Exclusivity.IGNORE}
      layer={Astal.Layer.OVERLAY}
      anchor={
        Astal.WindowAnchor.TOP |
        Astal.WindowAnchor.BOTTOM |
        Astal.WindowAnchor.LEFT |
        Astal.WindowAnchor.RIGHT
      }
      keymode={Astal.Keymode.NONE}
      canFocus={false}
      focusable={false}
      canTarget={false}
      visible={true}
      setup={(win: any) => {
        const applyClickThrough = () => {
          const surface = win.get_surface();
          if (surface) {
            surface.set_input_region(new Cairo.Region());
          }
        };
        win.connect("realize", applyClickThrough);
        win.connect("show", applyClickThrough);
      }}
    >
      <box cssClasses={["lumn-glow"]} hexpand vexpand canTarget={false} />
    </window>
  );
}
