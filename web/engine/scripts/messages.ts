// What a stage and its worker say to each other. Each that has scripts in there has a number, and what is said to it or by it has that
// number too: see scripts.ts.
import type { OfEffects, ToEffects } from "../effects/messages";
import type { OfWidget, ToWidget } from "./widget";

export type ToWorker =
  | {
      is: "start";
      wasm: ArrayBuffer;
      /** It was silent before: it is to say whose turn it is. */
      isWatched: boolean;
    }
  /** The page itself has too much to do. */
  | { is: "behind" }
  | { is: "effects"; of: number; say: ToEffects }
  | { is: "widget"; of: number; say: ToWidget }
  /** It is over, and nothing of it stays. */
  | { is: "end"; of: number }
  /** Whether this text is a script at all. Nothing of it runs. */
  | { is: "look"; source: string };

/** The first thing in a script that can't be read, and where. */
export interface Mistake {
  line: number;
  why: string;
}

/** A script is over, by its place among those it was started with, and why. `rests`: it does no harm, and is only too much for this PC now. */
export type Over = { is: "stopped"; script: number; why: string } | { is: "rests"; script: number; why: string };

export type FromWorker =
  /** The sandbox is there: from now on it is never silent. */
  | { is: "awake" }
  /** A sign of life, and when it was given, in milliseconds since 1970. */
  | { is: "beat"; at: number }
  /** It has nothing to do until it hears something. `heard`: how much it has heard so far. */
  | { is: "asleep"; heard: number }
  /** From now on it is busy with this script, or with none of them. Said only when it is watched. */
  | { is: "turn"; of?: number; script?: number }
  | { is: "said"; of: number; say: OfEffects | OfWidget }
  /** `isBroken`: it can't look at another one. */
  | { is: "looked"; mistake?: Mistake; isBroken?: boolean }
  /** One of them broke it. It was stopped, and the others need another worker. */
  | { is: "broken" }
  /** Nothing can run here. */
  | { is: "failed"; why: string };
