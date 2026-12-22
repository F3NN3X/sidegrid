// The signs of life of the worker: whoever runs a script says so here first. One that hangs is known by the silence after it.
import { BEAT } from "./limits";
import type { FromWorker } from "./messages";

export interface Pulse {
  /** From now on this script is run, or none of them. */
  turn(script?: number): void;
  /** There may be nothing left to do. */
  settle(): void;
  /** The sandbox gave way under a script, which was said before. */
  broke(): void;
}

export class Heart {
  readonly #post: (message: FromWorker) => void;
  /** Somebody wants to know whose turn it is. */
  readonly #isWatched: boolean;
  #beat = Number.NEGATIVE_INFINITY;
  readonly settle: () => void;

  constructor(post: (message: FromWorker) => void, isWatched: boolean, settle: () => void) {
    [this.#post, this.#isWatched, this.settle] = [post, isWatched, settle];
  }

  /** Gives a sign of life when one is due. */
  #turn(of?: number, script?: number) {
    if (this.#isWatched) this.#post({ is: "turn", of, script });
    const at = performance.now();
    if (at - this.#beat < BEAT) return;
    this.#beat = at;
    this.#post({ is: "beat", at: performance.timeOrigin + at });
  }

  /** For whoever has this number. */
  of = (of: number): Pulse => ({
    turn: (script) => (script === undefined ? this.#turn() : this.#turn(of, script)),
    settle: this.settle,
    broke: () => this.#post({ is: "broken" }),
  });

  /** After a rest the first sign is due at once. */
  rested() {
    this.#beat = Number.NEGATIVE_INFINITY;
  }
}
