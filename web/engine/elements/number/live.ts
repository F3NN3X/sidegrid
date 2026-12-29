import type { Shown } from "../../scope";

/** So many ms are between two times it is written, or nobody could read it, and so long nothing is heard before it says so. */
const [EVERY, HUSH] = [333, 1000];
/** The dB that a meter begins at. What is written as this is nothing that can be heard. */
const QUIETEST = -60;

const isHeard = ({ value }: Shown) => typeof value === "number" && Math.round(value) > QUIETEST;

/** As wide as the widest dB, and as the words: none moves what is beside it. */
const widest = (): [string, string] => ["-000", "dB"];

/**
 * How loud something is, so that it can be read: the loudest since it was last written, a few times a second. Pure but for the time it is
 * given.
 */
export class Live {
  #loudest: Shown | undefined;
  #last: Shown | undefined;
  #isMuted = false;
  #heardAt = Number.NEGATIVE_INFINITY;
  #writtenAt = Number.NEGATIVE_INFINITY;

  /** Something was read. What is muted says so at once, and is heard again at once. */
  tell(now: Shown, at: number, isMuted: boolean) {
    if (isMuted !== this.#isMuted) {
      [this.#isMuted, this.#loudest] = [isMuted, undefined];
      this.#heardAt = this.#writtenAt = Number.NEGATIVE_INFINITY;
    }
    this.#last = now;
    if (isMuted || !isHeard(now)) {
      this.#loudest ??= now;
      return;
    }
    this.#heardAt = at;
    if (!this.#loudest || !isHeard(this.#loudest) || Number(now.value) > Number(this.#loudest.value))
      this.#loudest = now;
  }

  /** Something else was written meanwhile: what it is by now is written at once. */
  again() {
    this.#loudest ??= this.#last;
    this.#writtenAt = Number.NEGATIVE_INFINITY;
  }

  /** What is written now, if anything, and in how many ms it has to be looked at again, if at all. */
  look(at: number): { say?: Shown; again?: number } {
    const next = this.#loudest;
    if (!next) return {};
    const wait = this.#writtenAt + EVERY - at;
    if (wait > 0) return { again: wait };
    // A short pause, as between two words, leaves the last number there.
    const hush = this.#heardAt + HUSH - at;
    if (!this.#isMuted && !isHeard(next) && hush > 0) return { again: hush };
    // What it is by now is told only once, so it is what the next time begins with.
    this.#loudest = this.#last === next ? undefined : this.#last;
    this.#writtenAt = at;
    const again = this.#loudest && EVERY;
    if (isHeard(next) && !this.#isMuted) return { say: { ...next, widest }, again };
    return {
      say: { ...next, text: this.#isMuted ? "Muted" : "Quiet", unit: "", state: "normal", role: "dim", widest },
      again,
    };
  }
}
