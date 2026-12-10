import { GLib, Variable } from "astal";
import Cava from "gi://AstalCava";
import { computeBassLevel, stepBassEnvelope } from "./AudioEnvelope.ts";

class AudioSyncService {
  readonly bassLevel = new Variable<number>(0);
  readonly isAudioActive = new Variable<boolean>(false);

  private currentEnvelope = 0;
  private lastSampleAtMs = 0;
  private decayTimerId: number | null = null;

  constructor() {
    const cava = Cava.get_default();
    if (!cava) {
      console.warn("[lumn] AstalCava not available; audio beat sync disabled.");
      return;
    }

    try {
      if (typeof cava.set_bars === "function") cava.set_bars(24);
      else cava.bars = 24;

      if (typeof cava.set_framerate === "function") cava.set_framerate(60);
      else cava.framerate = 60;

      if (typeof cava.set_low_cutoff === "function") cava.set_low_cutoff(20);
      else cava.lowCutoff = 20;

      if (typeof cava.set_high_cutoff === "function") cava.set_high_cutoff(150);
      else cava.highCutoff = 150;
    } catch (err) {
      console.warn("[lumn] Could not configure Cava parameters:", err);
    }

    cava.connect("notify::values", () => {
      const target = computeBassLevel(cava.values);
      this.currentEnvelope = stepBassEnvelope(this.currentEnvelope, target);
      this.lastSampleAtMs = Date.now();

      if (this.currentEnvelope > 0.005) {
        this.isAudioActive.set(true);
        this.bassLevel.set(this.currentEnvelope);
        this.ensureDecayWatchdog();
      } else if (this.bassLevel.get() !== 0) {
        this.bassLevel.set(0);
        this.isAudioActive.set(false);
      }
    });
  }

  /**
   * Ensures the envelope smoothly decays to 0 and stops polling when PipeWire/Cava goes silent.
   */
  private ensureDecayWatchdog(): void {
    if (this.decayTimerId !== null) return;

    this.decayTimerId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 32, () => {
      const silenceMs = Date.now() - this.lastSampleAtMs;
      if (silenceMs > 120) {
        this.currentEnvelope = stepBassEnvelope(this.currentEnvelope, 0);
        this.bassLevel.set(this.currentEnvelope);

        if (this.currentEnvelope <= 0) {
          this.isAudioActive.set(false);
          this.decayTimerId = null;
          return false; // Stop timer at idle -> 0% CPU
        }
      }
      return true;
    });
  }
}

export const audioSyncService = new AudioSyncService();
