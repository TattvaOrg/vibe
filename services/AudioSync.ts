import GLib from "gi://GLib?version=2.0";
import Gio from "gi://Gio?version=2.0";
import { createState } from "gnim";
import { computeBassLevel, stepBassEnvelope } from "./AudioEnvelope.ts";

const [bassLevel, setBassLevel] = createState<number>(0);
const [isAudioActive, setIsAudioActive] = createState<boolean>(false);

class AudioSyncService {
  readonly bassLevel = bassLevel;
  readonly isAudioActive = isAudioActive;

  private currentEnvelope = 0;
  private lastSampleAtMs = 0;
  private decayTimerId: number | null = null;

  constructor() {
    this.init().catch((err) => {
      console.warn("[lumn] AudioSync initialization failed:", err);
    });
  }

  private async init(): Promise<void> {
    try {
      const mod = await import("gi://AstalCava");
      const cava = mod.default.get_default();
      if (cava) {
        if (typeof cava.set_bars === "function") cava.set_bars(24);
        else cava.bars = 24;
        if (typeof cava.set_framerate === "function") cava.set_framerate(60);
        else cava.framerate = 60;
        if (typeof cava.set_low_cutoff === "function") cava.set_low_cutoff(20);
        else cava.lowCutoff = 20;
        if (typeof cava.set_high_cutoff === "function") cava.set_high_cutoff(150);
        else cava.highCutoff = 150;

        cava.connect("notify::values", () => this.handleBars(cava.values));
        return;
      }
    } catch {
      // AstalCava typelib not installed; fall back to cava CLI
    }

    this.startCavaCliFallback();
  }

  private handleBars(values: number[]): void {
    const target = computeBassLevel(values);
    this.currentEnvelope = stepBassEnvelope(this.currentEnvelope, target);
    this.lastSampleAtMs = Date.now();

    if (this.currentEnvelope > 0.005) {
      setIsAudioActive(true);
      setBassLevel(this.currentEnvelope);
      this.ensureDecayWatchdog();
    } else if (this.bassLevel.get() !== 0) {
      setBassLevel(0);
      setIsAudioActive(false);
    }
  }

  private startCavaCliFallback(): void {
    try {
      const cfgPath = "/tmp/lumn-cava.ini";
      const cfgContent = [
        "[general]",
        "framerate = 60",
        "bars = 16",
        "lower_cutoff_freq = 20",
        "higher_cutoff_freq = 150",
        "[output]",
        "method = raw",
        "raw_target = /dev/stdout",
        "data_format = ascii",
        "ascii_max_range = 1000",
        "",
      ].join("\n");

      Gio.File.new_for_path(cfgPath).replace_contents(
        new TextEncoder().encode(cfgContent),
        null,
        false,
        Gio.FileCreateFlags.REPLACE_DESTINATION,
        null,
      );

      const proc = Gio.Subprocess.new(
        ["cava", "-p", cfgPath],
        Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE,
      );
      const stdout = proc.get_stdout_pipe();
      if (!stdout) return;

      const stream = new Gio.DataInputStream({ base_stream: stdout });
      const readNext = () => {
        stream.read_line_async(GLib.PRIORITY_DEFAULT, null, (_s, res) => {
          try {
            const [lineBytes] = stream.read_line_finish(res);
            if (!lineBytes) return;
            const line = new TextDecoder().decode(lineBytes).trim();
            if (line.length > 0) {
              const vals = line
                .split(";")
                .filter((x) => x.length > 0)
                .map((x) => Math.min(1, Math.max(0, Number(x) / 1000)));
              if (vals.length > 0) {
                this.handleBars(vals);
              }
            }
            readNext();
          } catch {
            // Stream closed
          }
        });
      };
      readNext();
    } catch (err) {
      console.warn("[lumn] Could not start cava fallback:", err);
    }
  }

  private ensureDecayWatchdog(): void {
    if (this.decayTimerId !== null) return;

    this.decayTimerId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 32, () => {
      const silenceMs = Date.now() - this.lastSampleAtMs;
      if (silenceMs > 120) {
        this.currentEnvelope = stepBassEnvelope(this.currentEnvelope, 0);
        setBassLevel(this.currentEnvelope);

        if (this.currentEnvelope <= 0) {
          setIsAudioActive(false);
          this.decayTimerId = null;
          return false;
        }
      }
      return true;
    });
  }
}

export const audioSyncService = new AudioSyncService();
