// What a card and the worker say to each other of the card's script.
import type { Box, Rules, Shaped } from "./answer";
import type { Over } from "./messages";

/** A place of the card that a drawing is asked for, by a number of its own. */
export interface Asked {
  key: number;
  name: string;
  w: number;
  h: number;
  /** How many px of the picture there are for each. */
  scale: number;
  /** The colours there, by their roles. */
  palette: Record<string, string>;
}

export type ToWidget =
  | { is: "start"; source: string /** The settings, as JSON. */; set: string; rules: Rules }
  /** Something it reads is another. `values` are those that are, each as JSON. What is left out is as it was. */
  | {
      is: "ask";
      values: Record<string, string>;
      my: Record<string, unknown>;
      width: number;
      height: number;
      draws: Asked[];
    };

/** What was drawn. A part that is as it was the last time is left out. */
export interface Drawing {
  key: number;
  picture?: ImageBitmap;
  places?: Partial<Shaped> & { boxes: Box[] };
}

export type OfWidget =
  | Over
  | {
      is: "answer";
      /** Milliseconds it took. */
      took: number;
      view?: Partial<Shaped>;
      draws: Drawing[];
    }
  /** It gave nothing that can be shown, this time. */
  | { is: "wrong"; took: number; why: string };
