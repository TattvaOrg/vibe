import { Variable } from "astal";
import Mpris, { type Player } from "gi://AstalMpris";
import GdkPixbuf from "gi://GdkPixbuf";
import { extractVibrantColorsFromPixels } from "./ColorMath.ts";

export interface NowPlayingInfo {
  title: string;
  artist: string;
  coverArt: string;
}

const DEFAULT_PALETTE: [string, string] = ["#38bdf8", "#a855f7"];

class AlbumColorsService {
  readonly colors = new Variable<[string, string]>(DEFAULT_PALETTE);
  readonly isPlaying = new Variable<boolean>(false);
  readonly nowPlaying = new Variable<NowPlayingInfo>({
    title: "",
    artist: "",
    coverArt: "",
  });

  private mpris = Mpris.get_default();
  private playerSignals = new Map<string, number[]>();
  private lastCoverPath = "";

  constructor() {
    for (const player of this.mpris.players) {
      this.watchPlayer(player);
    }

    this.mpris.connect("player-added", (_m, player: Player) => {
      this.watchPlayer(player);
      this.syncBestPlayer();
    });

    this.mpris.connect("player-closed", (_m, player: Player) => {
      const ids = this.playerSignals.get(player.busName);
      if (ids) {
        for (const id of ids) player.disconnect(id);
        this.playerSignals.delete(player.busName);
      }
      this.syncBestPlayer();
    });

    this.syncBestPlayer();
  }

  private watchPlayer(player: Player): void {
    if (this.playerSignals.has(player.busName)) return;
    const ids = [
      player.connect("notify::playback-status", () => this.syncBestPlayer()),
      player.connect("notify::cover-art", () => this.syncBestPlayer()),
      player.connect("notify::title", () => this.syncBestPlayer()),
    ];
    this.playerSignals.set(player.busName, ids);
  }

  private syncBestPlayer(): void {
    const players = this.mpris.players;
    const active =
      players.find((p) => p.playbackStatus === Mpris.PlaybackStatus.PLAYING) ??
      players.find((p) => p.playbackStatus === Mpris.PlaybackStatus.PAUSED) ??
      players[0];

    if (!active) {
      this.isPlaying.set(false);
      this.nowPlaying.set({ title: "", artist: "", coverArt: "" });
      return;
    }

    const playing = active.playbackStatus === Mpris.PlaybackStatus.PLAYING;
    this.isPlaying.set(playing);

    const coverArt = active.coverArt || "";
    this.nowPlaying.set({
      title: active.title || "",
      artist: active.artist || "",
      coverArt,
    });

    if (coverArt && coverArt !== this.lastCoverPath) {
      this.lastCoverPath = coverArt;
      this.extractFromCover(coverArt);
    }
  }

  private extractFromCover(filePath: string): void {
    try {
      const cleanPath = filePath.startsWith("file://")
        ? decodeURIComponent(filePath.slice(7))
        : filePath;

      const pixbuf = GdkPixbuf.Pixbuf.new_from_file_at_scale(
        cleanPath,
        64,
        64,
        true,
      );
      const pixels = pixbuf.get_pixels();
      const channels = pixbuf.get_n_channels();
      const palette = extractVibrantColorsFromPixels(
        pixels,
        channels,
        DEFAULT_PALETTE,
      );
      this.colors.set(palette);
    } catch (err) {
      console.warn("[lumn] Could not extract album art colors:", err);
    }
  }
}

export const albumColorsService = new AlbumColorsService();
