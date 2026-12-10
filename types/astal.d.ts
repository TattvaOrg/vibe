declare module "astal" {
  export class Variable<T> {
    constructor(init: T);
    static derive<A, R>(deps: [Variable<A>], fn: (a: A) => R): Variable<R>;
    static derive<A, B, R>(deps: [Variable<A>, Variable<B>], fn: (a: A, b: B) => R): Variable<R>;
    static derive<A, B, C, R>(deps: [Variable<A>, Variable<B>, Variable<C>], fn: (a: A, b: B, c: C) => R): Variable<R>;
    static derive<A, B, C, D, R>(
      deps: [Variable<A>, Variable<B>, Variable<C>, Variable<D>],
      fn: (a: A, b: B, c: C, d: D) => R,
    ): Variable<R>;
    static derive<T extends unknown[], R>(deps: Variable<unknown>[], fn: (...args: T) => R): Variable<R>;
    get(): T;
    set(value: T): void;
    subscribe(callback: (value: T) => void): () => void;
    drop(): void;
  }

  export const GLib: {
    get_user_config_dir(): string;
    mkdir_with_parents(path: string, mode: number): number;
    timeout_add(priority: number, interval: number, fn: () => boolean): number;
    source_remove(id: number): boolean;
    PRIORITY_DEFAULT: number;
  };

  export function readFile(path: string): string;
  export function writeFile(path: string, content: string): void;
  export function monitorFile(path: string, callback: () => void): { cancel(): void };
  export function bind<T>(variable: Variable<T>): {
    as<R>(transform: (value: T) => R): R;
  };
}

declare module "*.css" {
  const content: string;
  export default content;
}

declare module "astal/gtk4" {
  export const Astal: {
    Layer: {
      BACKGROUND: number;
      BOTTOM: number;
      TOP: number;
      OVERLAY: number;
    };
    Exclusivity: {
      NORMAL: number;
      EXCLUSIVE: number;
      IGNORE: number;
    };
    Keymode: {
      NONE: number;
      EXCLUSIVE: number;
      ON_DEMAND: number;
    };
    WindowAnchor: {
      NONE: number;
      TOP: number;
      BOTTOM: number;
      LEFT: number;
      RIGHT: number;
    };
    Window: any;
  };

  export const Gtk: {
    StyleContext: {
      add_provider_for_display(display: any, provider: any, priority: number): void;
    };
    CssProvider: new () => {
      load_from_string(css: string): void;
      load_from_data(css: string, len: number): void;
    };
    Orientation: {
      HORIZONTAL: number;
      VERTICAL: number;
    };
    Align: {
      FILL: number;
      START: number;
      END: number;
      CENTER: number;
    };
    STYLE_PROVIDER_PRIORITY_APPLICATION: number;
    Window: any;
    Box: any;
    Label: any;
    Switch: any;
    Scale: any;
    Button: any;
    ColorDialog: new () => any;
    ColorDialogButton: any;
    DropDown: any;
    StringList: {
      new (strings: string[]): any;
    };
  };

  export const Gdk: {
    Display: {
      get_default(): {
        get_monitors(): {
          get_n_items(): number;
          get_item(index: number): GdkMonitor | null;
        };
      } | null;
    };
    RGBA: new () => {
      red: number;
      green: number;
      blue: number;
      alpha: number;
      parse(spec: string): boolean;
      to_string(): string;
    };
  };

  export interface GdkMonitor {
    get_connector(): string | null;
    get_model(): string | null;
    get_geometry(): { x: number; y: number; width: number; height: number };
  }

  export function hook(widget: any, object: any, signal: string, callback: (...args: any[]) => void): void;

  export namespace JSX {
    type Element = any;
    interface IntrinsicElements {
      [elemName: string]: any;
    }
  }
}

declare module "astal/gtk4/jsx-runtime" {
  export function jsx(type: any, props: any, key?: any): any;
  export function jsxs(type: any, props: any, key?: any): any;
  export const Fragment: unique symbol;
  export namespace JSX {
    type Element = any;
    interface IntrinsicElements {
      [elemName: string]: any;
    }
  }
}

declare module "astal/gtk4/app" {
  const app: {
    start(config: {
      css?: string;
      instanceName?: string;
      main(): void;
      requestHandler?(request: string, res: (response: string) => void): void;
    }): void;
    get_monitors(): any[];
    get_window(name: string): any;
    toggle_window(name: string): void;
    quit(code?: number): void;
    connect(signal: string, cb: (...args: any[]) => void): number;
  };
  export default app;
}

declare module "gi://AstalMpris" {
  export interface Player {
    busName: string;
    identity: string;
    playbackStatus: number;
    coverArt: string;
    title: string;
    artist: string;
    connect(signal: string, cb: (...args: any[]) => void): number;
    disconnect(id: number): void;
  }

  const Mpris: {
    PlaybackStatus: {
      PLAYING: number;
      PAUSED: number;
      STOPPED: number;
    };
    get_default(): {
      players: Player[];
      connect(signal: string, cb: (...args: any[]) => void): number;
    };
  };
  export default Mpris;
}

declare module "gi://AstalCava" {
  const Cava: {
    get_default(): {
      bars: number;
      framerate: number;
      lowCutoff: number;
      highCutoff: number;
      values: number[];
      set_bars?(bars: number): void;
      set_framerate?(fps: number): void;
      set_low_cutoff?(hz: number): void;
      set_high_cutoff?(hz: number): void;
      connect(signal: string, cb: (...args: any[]) => void): number;
    } | null;
  };
  export default Cava;
}

declare module "gi://AstalTray" {
  const Tray: {
    get_default(): {
      items: any[];
      connect(signal: string, cb: (...args: any[]) => void): number;
    };
  };
  export default Tray;
}

declare module "gi://GdkPixbuf" {
  const GdkPixbuf: {
    Pixbuf: {
      new_from_file_at_scale(
        filename: string,
        width: number,
        height: number,
        preserveAspectRatio: boolean,
      ): {
        get_width(): number;
        get_height(): number;
        get_n_channels(): number;
        get_has_alpha(): boolean;
        get_rowstride(): number;
        get_pixels(): Uint8Array;
      };
    };
  };
  export default GdkPixbuf;
}

declare module "gi://cairo" {
  const cairo: {
    Region: new () => any;
  };
  export default cairo;
}

declare module "gi://Gio" {
  const Gio: {
    Menu: new () => any;
    SimpleActionGroup: new () => any;
  };
  export default Gio;
}
