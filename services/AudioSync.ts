import GLib from "gi://GLib?version=2.0";
import Cava from "gi://AstalCava";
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
        setIsAudioActive(true);
        setBassLevel(this.currentEnvelope);
        this.ensureDecayWatchdog();
      } else if (this.bassLevel.get() !== 0) {
        setBassLevel(0);
        setIsAudioActive(false);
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
        setBassLevel(this.currentEnvelope);

        if (this.currentEnvelope <= 0) {
          setIsAudioActive(false);
          this.decayTimerId = null;
          return false; // Stop timer at idle -> 0% CPU
        }
      }
      return true;
    });
  }
}

export const audioSyncService = new AudioSyncService();
