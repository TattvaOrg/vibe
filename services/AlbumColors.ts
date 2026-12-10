import GLib from "gi://GLib?version=2.0";
import GdkPixbuf from "gi://GdkPixbuf";
import Gio from "gi://Gio?version=2.0";
import { createState } from "gnim";
import { extractVibrantColorsFromPixels } from "./ColorMath.ts";

export interface NowPlayingInfo {
  title: string;
  artist: string;
  coverArt: string;
}

const DEFAULT_PALETTE: [string, string] = ["#38bdf8", "#a855f7"];

const [colors, setColors] = createState<[string, string]>(DEFAULT_PALETTE);
const [isPlaying, setIsPlaying] = createState<boolean>(false);
const [nowPlaying, setNowPlaying] = createState<NowPlayingInfo>({
  title: "",
  artist: "",
  coverArt: "",
});

class AlbumColorsService {
  readonly colors = colors;
  readonly isPlaying = isPlaying;
  readonly nowPlaying = nowPlaying;

  private lastCoverPath = "";

  constructor() {
    this.init().catch((err) => {
      console.warn("[lumn] AlbumColors initialization failed:", err);
    });
  }

  private async init(): Promise<void> {
    try {
      const mod = await import("gi://AstalMpris");
      const Mpris = mod.default;
      const mpris = Mpris.get_default();
      const playerSignals = new Map<string, number[]>();

      const syncBestPlayer = () => {
        const players = mpris.players;
        const active =
          players.find((p) => p.playbackStatus === Mpris.PlaybackStatus.PLAYING) ??
          players.find((p) => p.playbackStatus === Mpris.PlaybackStatus.PAUSED) ??
          players[0];

        if (!active) {
          setIsPlaying(false);
          setNowPlaying({ title: "", artist: "", coverArt: "" });
          return;
        }

        const playing = active.playbackStatus === Mpris.PlaybackStatus.PLAYING;
        this.applyTrackState(playing, active.title || "", active.artist || "", active.coverArt || "");
      };

      const watchPlayer = (player: any) => {
        if (playerSignals.has(player.busName)) return;
        const ids = [
          player.connect("notify::playback-status", syncBestPlayer),
          player.connect("notify::cover-art", syncBestPlayer),
          player.connect("notify::title", syncBestPlayer),
        ];
        playerSignals.set(player.busName, ids);
      };

      for (const player of mpris.players) watchPlayer(player);
      mpris.connect("player-added", (_m: any, p: any) => {
        watchPlayer(p);
        syncBestPlayer();
      });
      mpris.connect("player-closed", (_m: any, p: any) => {
        const ids = playerSignals.get(p.busName);
        if (ids) {
          for (const id of ids) p.disconnect(id);
          playerSignals.delete(p.busName);
        }
        syncBestPlayer();
      });
      syncBestPlayer();
      return;
    } catch {
      // AstalMpris typelib not installed; fall back to playerctl --follow
    }

    this.startPlayerctlFallback();
  }

  private applyTrackState(playing: boolean, title: string, artist: string, coverArt: string): void {
    setIsPlaying(playing);
    setNowPlaying({ title, artist, coverArt });

    if (coverArt && coverArt !== this.lastCoverPath) {
      this.lastCoverPath = coverArt;
      this.extractFromCover(coverArt);
    }
  }

  private startPlayerctlFallback(): void {
    try {
      const proc = Gio.Subprocess.new(
        [
          "playerctl",
          "--follow",
          "metadata",
          "--format",
          "{{status}}\t{{title}}\t{{artist}}\t{{mpris:artUrl}}",
        ],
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
            const line = new TextDecoder().decode(lineBytes);
            const [status = "", title = "", artist = "", artUrl = ""] = line.split("\t");
            this.applyTrackState(
              status.trim().toLowerCase() === "playing",
              title.trim(),
              artist.trim(),
              artUrl.trim(),
            );
            readNext();
          } catch {
            // Stream closed
          }
        });
      };
      readNext();
    } catch (err) {
      console.warn("[lumn] Could not start playerctl fallback:", err);
    }
  }

  private extractFromCover(uriOrPath: string): void {
    try {
      if (uriOrPath.startsWith("http://") || uriOrPath.startsWith("https://")) {
        const tmpPath = "/tmp/lumn-cover-art";
        const proc = Gio.Subprocess.new(
          ["curl", "-sL", "--max-time", "3", "-o", tmpPath, uriOrPath],
          Gio.SubprocessFlags.NONE,
        );
        proc.wait_async(null, (_p, res) => {
          try {
            if (proc.wait_finish(res)) {
              this.extractLocalFile(tmpPath);
            }
          } catch {
            // Ignore download error
          }
        });
        return;
      }

      const cleanPath = uriOrPath.startsWith("file://")
        ? decodeURIComponent(uriOrPath.slice(7))
        : uriOrPath;
      this.extractLocalFile(cleanPath);
    } catch (err) {
      console.warn("[lumn] Could not extract album art colors:", err);
    }
  }

  private extractLocalFile(path: string): void {
    try {
      const pixbuf = GdkPixbuf.Pixbuf.new_from_file_at_scale(path, 64, 64, true);
      const pixels = pixbuf.get_pixels();
      const channels = pixbuf.get_n_channels();
      const palette = extractVibrantColorsFromPixels(pixels, channels, DEFAULT_PALETTE);
      setColors(palette);
    } catch (err) {
      console.warn("[lumn] Could not decode album art:", err);
    }
  }
}

export const albumColorsService = new AlbumColorsService();
