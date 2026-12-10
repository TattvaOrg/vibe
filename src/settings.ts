import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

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

interface TrackColorsPayload {
  primary: string;
  secondary: string;
  playing: boolean;
  title: string;
  artist: string;
}

let currentConfig: LumnConfig;

const modeToggle = document.getElementById("mode-toggle") as HTMLInputElement;
const overrideToggle = document.getElementById("override-toggle") as HTMLInputElement;
const colorPickers = document.getElementById("color-pickers") as HTMLDivElement;
const primaryColor = document.getElementById("primary-color") as HTMLInputElement;
const secondaryColor = document.getElementById("secondary-color") as HTMLInputElement;
const thickness = document.getElementById("thickness") as HTMLInputElement;
const glowSpread = document.getElementById("glow-spread") as HTMLInputElement;
const cornerRadius = document.getElementById("corner-radius") as HTMLInputElement;
const thicknessVal = document.getElementById("thickness-val") as HTMLSpanElement;
const spreadVal = document.getElementById("spread-val") as HTMLSpanElement;
const radiusVal = document.getElementById("radius-val") as HTMLSpanElement;
const targetMonitor = document.getElementById("target-monitor") as HTMLSelectElement;
const nowPlaying = document.getElementById("now-playing") as HTMLParagraphElement;
const closeBtn = document.getElementById("close-btn") as HTMLButtonElement;

function renderConfig(cfg: LumnConfig): void {
  currentConfig = cfg;
  modeToggle.checked = cfg.mode === "music_sync";
  overrideToggle.checked = cfg.overrideColors;
  colorPickers.classList.toggle("hidden", !cfg.overrideColors);
  primaryColor.value = cfg.primaryColor;
  secondaryColor.value = cfg.secondaryColor;
  thickness.value = String(cfg.thickness);
  glowSpread.value = String(cfg.glowSpread);
  cornerRadius.value = String(cfg.cornerRadius);
  thicknessVal.textContent = `${Math.round(cfg.thickness)}px`;
  spreadVal.textContent = `${Math.round(cfg.glowSpread)}px`;
  radiusVal.textContent = `${Math.round(cfg.cornerRadius)}px`;
  targetMonitor.value = cfg.targetMonitor;
}

async function savePatch(patch: Partial<LumnConfig>): Promise<void> {
  const next = await invoke<LumnConfig>("update_config", {
    patch: { ...currentConfig, ...patch },
  });
  renderConfig(next);
}

async function init(): Promise<void> {
  const monitors = await invoke<string[]>("list_monitors");
  for (const name of monitors) {
    const opt = document.createElement("option");
    opt.value = name;
    opt.textContent = name;
    targetMonitor.appendChild(opt);
  }

  renderConfig(await invoke<LumnConfig>("get_config"));

  const track = await invoke<TrackColorsPayload>("get_track_state");
  if (track.title) {
    nowPlaying.textContent = track.artist ? `${track.title} — ${track.artist}` : track.title;
  }

  modeToggle.addEventListener("change", () => {
    void savePatch({ mode: modeToggle.checked ? "music_sync" : "static" });
  });
  overrideToggle.addEventListener("change", () => {
    void savePatch({ overrideColors: overrideToggle.checked });
  });
  primaryColor.addEventListener("input", () => {
    void savePatch({ primaryColor: primaryColor.value });
  });
  secondaryColor.addEventListener("input", () => {
    void savePatch({ secondaryColor: secondaryColor.value });
  });
  thickness.addEventListener("input", () => {
    void savePatch({ thickness: Number(thickness.value) });
  });
  glowSpread.addEventListener("input", () => {
    void savePatch({ glowSpread: Number(glowSpread.value) });
  });
  cornerRadius.addEventListener("input", () => {
    void savePatch({ cornerRadius: Number(cornerRadius.value) });
  });
  targetMonitor.addEventListener("change", () => {
    void savePatch({ targetMonitor: targetMonitor.value });
  });
  closeBtn.addEventListener("click", () => {
    void getCurrentWindow().hide();
  });

  await listen<TrackColorsPayload>("track-colors", (ev) => {
    const t = ev.payload;
    nowPlaying.textContent = t.title
      ? t.artist
        ? `${t.title} — ${t.artist}`
        : t.title
      : "Ambient Rim Lighting";
  });

  await listen<LumnConfig>("config-updated", (ev) => {
    renderConfig(ev.payload);
  });
}

void init();
