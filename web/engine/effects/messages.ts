// What a stage and its worker say to each other. Nothing here is ever a text or a value of a card.
import type { WireTheme } from "../../formats/types";

export type Layer = "behind" | "cards" | "over";
export type Level = "full" | "calm";

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** A card as an effect sees it. Its id is only its place among the others. */
export interface CardSeen extends Box {
  id: number;
  variant: number;
  state: string;
  /** From 0 to 1 in coarse steps: about how busy it is. */
  load: number;
  texts: Box[];
}

/** px of its round corners, for what is kept inside it. */
export type CardTold = CardSeen & { round: number };

export type Happened =
  | { name: "arrive"; card: number; after?: number }
  | { name: "state"; card: number; to: string }
  | { name: "change"; card: number; up: boolean }
  | { name: "alert"; to: string }
  | { name: "touch"; x: number; y: number };

export interface Script {
  name: string;
  layer: Layer;
  source: string;
}

export interface Size {
  width: number;
  height: number;
}

/** A short moment of a card that the page draws by itself: where, and how often it turns between light and dark. */
export interface Moment {
  at: Box;
  turns: number;
}

/** What is on the page now. What is left out is as it was. */
export interface Scene {
  /** `scale`: how many px of the picture there are for each. */
  size?: Size & { scale: number };
  /** Every role as #rrggbb. */
  palette?: Record<string, string>;
  cards?: CardTold[];
  /** They are other cards than before, on another page. */
  isNew?: boolean;
  events?: Happened[];
  moment?: Moment;
  /** Nobody can see the page. */
  isHidden?: boolean;
  /** The page itself has too much to do. */
  isBehind?: boolean;
}

export type ToWorker =
  | {
      is: "start";
      wasm: ArrayBuffer;
      scripts: Script[];
      canvases: Partial<Record<Layer, OffscreenCanvas>>;
      level: Level;
      options: WireTheme["options"];
      scene: Scene;
      /** It was silent before: it is to say whose turn it is. */
      isWatched: boolean;
    }
  | ({ is: "scene" } & Scene)
  | { is: "image"; name: string; image?: ImageBitmap };

export type FromWorker =
  /** The sandbox is there: from now on it is never silent. */
  | { is: "awake" }
  /** A sign of life, and when it was given, in milliseconds since 1970. */
  | { is: "beat"; at: number }
  /** It has heard that nobody can see the page, and does nothing until somebody can. */
  | { is: "asleep" }
  /** From now on it is busy with this script, or with none of them. Said only when it is watched. */
  | { is: "turn"; script?: number }
  /** A script is over, by its place among those it was started with, and why. */
  | { is: "stopped"; script: number; why: string }
  /** The same, but it does no harm: it is only too much for this PC now. */
  | { is: "rests"; script: number; why: string }
  | { is: "image"; name: string }
  /** Nothing can run here. */
  | { is: "failed"; why: string };
