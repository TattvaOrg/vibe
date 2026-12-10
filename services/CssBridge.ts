import { Gdk, Gtk } from "astal/gtk4";
import type { LumnConfig } from "./Config.ts";

function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.replace("#", "");
  const r = parseInt(clean.slice(0, 2), 16) || 56;
  const g = parseInt(clean.slice(2, 4), 16) || 189;
  const b = parseInt(clean.slice(4, 6), 16) || 248;
  const a = Math.max(0, Math.min(1, alpha)).toFixed(3);
  return `rgba(${r}, ${g}, ${b}, ${a})`;
}

export function buildGlowCss(params: {
  config: LumnConfig;
  albumColors: [string, string];
  bassLevel: number;
  isPlaying: boolean;
}): string {
  const { config, albumColors, bassLevel, isPlaying } = params;
  const [primaryHex, secondaryHex] = config.overrideColors
    ? [config.primaryColor, config.secondaryColor]
    : albumColors;

  const isStatic = config.mode === "static";
  const isActive = isStatic || isPlaying || bassLevel > 0.004;

  // Smoothly expand spread & brightness on bass hits without harsh flickering
  const beatBoost = isStatic ? 0 : bassLevel;
  const rimPx = Math.round(config.thickness * (1 + beatBoost * 0.45));
  const midPx = Math.round(config.glowSpread * 0.55 * (1 + beatBoost * 0.5));
  const spreadPx = Math.round(config.glowSpread * (1 + beatBoost * 0.65));
  const masterOpacity = isActive
    ? Math.min(1, config.opacity * (1 + beatBoost * 0.25))
    : 0;

  const pRim = hexToRgba(primaryHex, 0.72 * masterOpacity);
  const pMid = hexToRgba(primaryHex, 0.38 * masterOpacity);
  const pSpill = hexToRgba(primaryHex, 0.26 * masterOpacity);
  const sMid = hexToRgba(secondaryHex, 0.38 * masterOpacity);
  const sSpill = hexToRgba(secondaryHex, 0.28 * masterOpacity);

  const offset = Math.max(6, Math.round(spreadPx * 0.14));

  return `
@define-color primary_color ${primaryHex};
@define-color secondary_color ${secondaryHex};

window.lumn-overlay {
  background: transparent;
}

.lumn-glow {
  border-radius: ${config.cornerRadius}px;
  opacity: ${isActive ? 1 : 0};
  background:
    radial-gradient(ellipse at 0% 0%, ${hexToRgba(primaryHex, 0.16 * masterOpacity)} 0%, transparent 55%),
    radial-gradient(ellipse at 100% 100%, ${hexToRgba(secondaryHex, 0.16 * masterOpacity)} 0%, transparent 55%);
  box-shadow:
    inset 0 0 ${rimPx}px ${Math.max(1, Math.round(rimPx * 0.2))}px ${pRim},
    inset ${offset}px ${offset}px ${midPx}px 0px ${pMid},
    inset -${offset}px -${offset}px ${midPx}px 0px ${sMid},
    inset 0 0 ${spreadPx}px ${Math.round(spreadPx * 0.08)}px ${pSpill},
    inset 0 0 ${Math.round(spreadPx * 1.35)}px ${Math.round(spreadPx * 0.12)}px ${sSpill};
  transition: background 500ms ease, box-shadow 80ms ease-out, opacity 400ms ease;
}
`;
}

class CssBridgeService {
  private provider = new Gtk.CssProvider();
  private registered = false;

  apply(params: {
    config: LumnConfig;
    albumColors: [string, string];
    bassLevel: number;
    isPlaying: boolean;
  }): void {
    const display = Gdk.Display.get_default();
    if (!display) return;

    if (!this.registered) {
      Gtk.StyleContext.add_provider_for_display(
        display,
        this.provider,
        Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION,
      );
      this.registered = true;
    }

    const css = buildGlowCss(params);
    if (typeof this.provider.load_from_string === "function") {
      this.provider.load_from_string(css);
    } else {
      this.provider.load_from_data(css, css.length);
    }
  }
}

export const cssBridge = new CssBridgeService();
