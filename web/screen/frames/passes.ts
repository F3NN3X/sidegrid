// The way of touches to whoever gives them to a web page: one after the other, as that way promises no order. While one is on its way,
// moves become one. A down or an up is never left out. It knows nothing of frames. No React.
import type { Spot } from "../sites/spot.ts";
import type { Place } from "./sight.ts";

export interface Finger {
  id: number;
  x: number;
  y: number;
}

export interface Pass {
  /** here: they lie still. With down the last finger is the new one, with up there is only the one that goes, and else there are all. */
  is: "down" | "move" | "here" | "up" | "cancel";
  /** What none of them is outside of. */
  frame?: Place;
  fingers?: Finger[];
  /** The site that keeps the user signed in which they are on. Left out: a frame of our page. */
  site?: Spot;
}

/** What fingers are on, from the first one until none is there. It outlives them here, as long as something of them waits. */
export interface Ground {
  /** Whether it is still there, and nothing new over it. */
  isSame(): boolean;
}

/** False: those fingers aren't there any more. It throws "late" when the page doesn't answer, and anything else when it can't be done. */
export type Send = (pass: Pass) => Promise<boolean>;

/** How long one has, in ms. The app itself gives up a little sooner, and says so. */
const LIMIT = 700;
/** So many in a row that can't be done, and it isn't tried again. */
const FAILS = 3;

export class Passes {
  #waiting: { pass: Pass; on?: Ground }[] = [];
  /** What the last one that was sent was on. */
  #last?: Ground;
  #isBusy = false;
  /** Another number after each time that all were let go: what was sent before that says nothing of those that are there now. */
  #turn = 0;
  #fails = 0;
  readonly #send: Send;
  readonly #told: { lost: (on?: Ground) => void; refused: () => void };

  /** `lost`: the fingers are gone there, and here they still are: those on this ground, or all. `refused`: it never works. */
  constructor(send: Send, told: { lost: (on?: Ground) => void; refused: () => void }) {
    [this.#send, this.#told] = [send, told];
  }

  /** Nothing of it is on its way or waits. */
  get isIdle() {
    return !this.#isBusy;
  }

  push(pass: Pass, on: Ground) {
    const last = this.#waiting.length - 1;
    if (last >= 0 && pass.is === "here") return;
    if (pass.is === "move" && this.#waiting[last]?.pass.is === "move") this.#waiting[last] = { pass, on };
    else this.#waiting.push({ pass, on });
    void this.#run();
  }

  /** All are gone, and what still waits is told to nobody. */
  cancel() {
    this.#turn++;
    this.#waiting = [{ pass: { is: "cancel" } }];
    void this.#run();
  }

  async #run() {
    if (this.#isBusy) return;
    this.#isBusy = true;
    for (let next = this.#waiting.shift(); next; next = this.#waiting.shift()) {
      const { pass, on } = next;
      if (on && (pass.is === "down" || pass.is === "up") && !on.isSame()) {
        this.#drop(on);
        continue;
      }
      if (on) this.#last = on;
      const turn = this.#turn;
      const how = await this.#one(pass);
      if (how === "done" && pass.is === "down") this.#fails = 0;
      const isRefused = how === "refused" && pass.is !== "cancel" && ++this.#fails === FAILS;
      // A page that is busy with what the last finger pressed answers late, and there is no finger to lose then.
      const after = this.#waiting[0]?.pass;
      const isOver = pass.is === "up" && (!after || (after.is === "down" && after.fingers?.length === 1));
      if (how !== "done" && pass.is !== "cancel" && !isOver && turn === this.#turn) {
        this.cancel();
        this.#told.lost();
      }
      if (isRefused) this.#told.refused();
    }
    this.#isBusy = false;
  }

  /** By the time its turn came, something else can be where it was: it would press that. */
  #drop(on: Ground) {
    this.#waiting = this.#waiting.filter((one) => one.on !== on);
    // Some of it was sent before, so a finger can be there.
    if (this.#last === on) this.#waiting.unshift({ pass: { is: "cancel" } });
    this.#told.lost(on);
  }

  async #one(pass: Pass): Promise<"done" | "lost" | "refused"> {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const late = new Promise<false>((done) => {
      timer = setTimeout(done, LIMIT, false);
    });
    try {
      return (await Promise.race([this.#send(pass), late])) ? "done" : "lost";
    } catch (why) {
      return why === "late" ? "lost" : "refused";
    } finally {
      clearTimeout(timer);
    }
  }
}
