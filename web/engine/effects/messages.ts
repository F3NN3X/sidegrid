// What a stage and its worker say to each other of the effects. Nothing here is ever a text or a value of a card.
import type { WireTheme } from "../../formats/types";
import type { Over } from "../scripts/messages";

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
  /** Milliseconds there are at least from one picture to the next. 0: as the pace has it. */
  least?: number;
}

export interface Start {
  is: "start";
  scripts: Script[];
  canvases: Partial<Record<Layer, OffscreenCanvas>>;
  level: Level;
  options: WireTheme["options"];
  scene: Scene;
}

export type ToEffects = Start | ({ is: "scene" } & Scene) | { is: "image"; name: string; image?: ImageBitmap };
export type OfEffects = Over | { is: "image"; name: string };
