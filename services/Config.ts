import { monitorFile, readFile, writeFile } from "ags/file";
import GLib from "gi://GLib?version=2.0";
import { createState } from "gnim";

export type LumnMode = "music_sync" | "static";

export interface LumnConfig {
  mode: LumnMode;
  overrideColors: boolean;
  primaryColor: string;
  secondaryColor: string;
  thickness: number; // Base rim thickness in px (6..90)
  glowSpread: number; // Ambient outer spill in px (20..260)
  opacity: number; // Master glow intensity (0.1..1.0)
  cornerRadius: number; // Screen corner radius in px (0..48)
  targetMonitor: string; // "all" or connector name e.g. "eDP-1"
}

export const DEFAULT_CONFIG: LumnConfig = {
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

export function getConfigDir(): string {
  return `${GLib.get_user_config_dir()}/ags/lumn`;
}

export function getConfigPath(): string {
  return `${getConfigDir()}/config.json`;
}

function clamp(n: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, n));
}

export function sanitizeConfig(raw: Partial<LumnConfig>): LumnConfig {
  return {
    mode: raw.mode === "static" ? "static" : "music_sync",
    overrideColors: Boolean(raw.overrideColors),
    primaryColor:
      typeof raw.primaryColor === "string" && /^#[0-9a-fA-F]{6}$/.test(raw.primaryColor)
        ? raw.primaryColor
        : DEFAULT_CONFIG.primaryColor,
    secondaryColor:
      typeof raw.secondaryColor === "string" && /^#[0-9a-fA-F]{6}$/.test(raw.secondaryColor)
        ? raw.secondaryColor
        : DEFAULT_CONFIG.secondaryColor,
    thickness: clamp(Number(raw.thickness ?? DEFAULT_CONFIG.thickness), 6, 90),
    glowSpread: clamp(Number(raw.glowSpread ?? DEFAULT_CONFIG.glowSpread), 20, 260),
    opacity: clamp(Number(raw.opacity ?? DEFAULT_CONFIG.opacity), 0.1, 1.0),
    cornerRadius: clamp(Number(raw.cornerRadius ?? DEFAULT_CONFIG.cornerRadius), 0, 48),
    targetMonitor:
      typeof raw.targetMonitor === "string" && raw.targetMonitor.trim().length > 0
        ? raw.targetMonitor.trim()
        : "all",
  };
}

const [configState, setConfigState] = createState<LumnConfig>(DEFAULT_CONFIG);

class ConfigService {
  readonly state = configState;
  private writing = false;

  constructor() {
    setConfigState(this.loadFromDisk());

    monitorFile(getConfigPath(), () => {
      if (this.writing) return;
      setConfigState(this.loadFromDisk());
    });
  }

  private loadFromDisk(): LumnConfig {
    const dir = getConfigDir();
    const path = getConfigPath();
    try {
      GLib.mkdir_with_parents(dir, 0o755);
      const raw = readFile(path);
      if (!raw.trim()) {
        this.saveToDisk(DEFAULT_CONFIG);
        return { ...DEFAULT_CONFIG };
      }
      return sanitizeConfig(JSON.parse(raw) as Partial<LumnConfig>);
    } catch {
      this.saveToDisk(DEFAULT_CONFIG);
      return { ...DEFAULT_CONFIG };
    }
  }

  private saveToDisk(cfg: LumnConfig): void {
    try {
      this.writing = true;
      GLib.mkdir_with_parents(getConfigDir(), 0o755);
      writeFile(getConfigPath(), JSON.stringify(cfg, null, 2));
    } catch (err) {
      console.error("[lumn] Failed to save config:", err);
    } finally {
      this.writing = false;
    }
  }

  update(patch: Partial<LumnConfig>): void {
    const next = sanitizeConfig({ ...this.state.get(), ...patch });
    setConfigState(next);
    this.saveToDisk(next);
  }
}

export const configService = new ConfigService();
