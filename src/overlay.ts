import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

interface LumnConfig {
  mode: "music_sync" | "static";
  overrideColors: boolean;
  primaryColor: string;
  secondaryColor: string;
  thickness: number;
  glowSpread: number;
  opacity: number;
  cornerRadius: number;
  targetMonitor: string;
}

interface AudioBeatPayload {
  bass: number;
  active: boolean;
}

interface TrackColorsPayload {
  primary: string;
  secondary: string;
  playing: boolean;
  title: string;
  artist: string;
}

function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.replace("#", "");
  const r = parseInt(clean.slice(0, 2), 16) || 56;
  const g = parseInt(clean.slice(2, 4), 16) || 189;
  const b = parseInt(clean.slice(4, 6), 16) || 248;
  return `rgba(${r}, ${g}, ${b}, ${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
}

let config: LumnConfig = {
  mode: "music_sync",
  overrideColors: false,
  primaryColor: "#38bdf8",
  secondaryColor: "#a855f7",
  thickness: 22,
  glowSpread: 96,
  opacity: 0.85,
  cornerRadius: 20,
  targetMonitor: "all",
};

let track: TrackColorsPayload = {
  primary: "#38bdf8",
  secondary: "#a855f7",
  playing: false,
  title: "",
  artist: "",
};

let bass = 0;
let rafScheduled = false;

function applyStyles(): void {
  rafScheduled = false;
  const root = document.documentElement.style;

  const isStatic = config.mode === "static";
  const isActive = isStatic || track.playing || bass > 0.004;
  const beat = isStatic ? 0 : bass;

  const primaryHex = config.overrideColors ? config.primaryColor : track.primary;
  const secondaryHex = config.overrideColors ? config.secondaryColor : track.secondary;

  const rimPx = Math.round(config.thickness * (1 + beat * 0.45));
  const midPx = Math.round(config.glowSpread * 0.55 * (1 + beat * 0.5));
  const spreadPx = Math.round(config.glowSpread * (1 + beat * 0.65));
  const offsetPx = Math.max(6, Math.round(spreadPx * 0.14));
  const master = isActive ? Math.min(1, config.opacity * (1 + beat * 0.25)) : 0;

  root.setProperty("--color-primary", hexToRgba(primaryHex, 0.72 * master));
  root.setProperty("--color-secondary", hexToRgba(secondaryHex, 0.72 * master));
  root.setProperty("--color-primary-soft", hexToRgba(primaryHex, 0.38 * master));
  root.setProperty("--color-secondary-soft", hexToRgba(secondaryHex, 0.38 * master));
  root.setProperty("--color-primary-spill", hexToRgba(primaryHex, 0.26 * master));
  root.setProperty("--color-secondary-spill", hexToRgba(secondaryHex, 0.26 * master));

  root.setProperty("--rim-thickness", `${rimPx}px`);
  root.setProperty("--mid-spread", `${midPx}px`);
  root.setProperty("--glow-spread", `${spreadPx}px`);
  root.setProperty("--spill-offset", `${offsetPx}px`);
  root.setProperty("--corner-radius", `${config.cornerRadius}px`);
  root.setProperty("--glow-opacity", isActive ? "1" : "0");
}

function scheduleRender(): void {
  if (!rafScheduled) {
    rafScheduled = true;
    requestAnimationFrame(applyStyles);
  }
}

async function init(): Promise<void> {
  try {
    config = await invoke<LumnConfig>("get_config");
    track = await invoke<TrackColorsPayload>("get_track_state");
  } catch {
    // Use defaults
  }
  scheduleRender();

  await listen<AudioBeatPayload>("audio-beat", (ev) => {
    bass = ev.payload.bass;
    scheduleRender();
  });

  await listen<TrackColorsPayload>("track-colors", (ev) => {
    track = ev.payload;
    scheduleRender();
  });

  await listen<LumnConfig>("config-updated", (ev) => {
    config = ev.payload;
    scheduleRender();
  });
}

void init();
