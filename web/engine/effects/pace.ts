// How many frames there are in a second. A PC that is slow, or has more to do, gets fewer before anything is stopped. Pure.
import { JUDGED, JUDGED_OVER, LOOKED_AT, MOST_SHARE, PACES, TOO_MANY } from "./limits";
import type { Level } from "./messages";

/** The last frames, and whether too many of them were bad. */
export class Tally {
  #last: boolean[] = [];

  add(isBad: boolean): boolean {
    this.#last.push(isBad);
    if (this.#last.length > LOOKED_AT) this.#last.shift();
    return this.#last.filter(Boolean).length >= TOO_MANY;
  }
  clear() {
    this.#last = [];
  }
}

/** A picture that comes this many milliseconds late is a timer's doing. */
const LATE = 16;

/** A piece of time: how long it was, what was done in it, and for whom. */
interface Piece<Who> {
  passed: number;
  took: number;
  drawing: number;
  late: number;
  each: Map<Who, number>;
}
type Counted = "passed" | "took" | "drawing" | "late";

/** What share of the time is taken, whichever frames it is taken in, and who takes the most of it. */
export class Spent<Who> {
  #from = 0;
  #now = piece<Who>();
  /** Those before it, the last one last. */
  #pieces: Piece<Who>[] = [];

  /** Nothing was done until now, and that doesn't count. */
  begin(now: number) {
    [this.#from, this.#now] = [now, piece()];
  }

  /** Begins again with nothing counted. */
  forget(now: number) {
    this.#pieces = [];
    this.begin(now);
  }

  /** A frame took so many milliseconds, the browser needs about `drawing` more for it, and it began `late`, by so many. */
  add(took: number, drawing: number, late: number) {
    this.#now.took += took;
    this.#now.drawing += drawing;
    this.#now.late += Math.max(late - LATE, 0);
  }

  /** So many of them were for this one. */
  addFor(who: Who, ms: number) {
    this.#now.each.set(who, (this.#now.each.get(who) ?? 0) + ms);
  }

  /**
   * Undefined until there is something to judge. `isOwn`: the effects took a good part of it, and it isn't only a PC that is busy. That one
   * makes a frame late as easily as slow, so only what is beyond that is theirs. `most`: who took the most of it.
   */
  judge(now: number): { isOver: boolean; isOwn: boolean; most?: Who } | undefined {
    const passed = now - this.#from;
    if (passed < JUDGED) return undefined;
    this.#pieces = [...this.#pieces, { ...this.#now, passed }].slice(-Math.max(...JUDGED_OVER));
    this.begin(now);
    for (const count of JUDGED_OVER) {
      if (this.#pieces.length < count) continue;
      const pieces = this.#pieces.slice(-count).toSorted((a, b) => shareOf([a]) - shareOf([b]));
      pieces.pop();
      if (shareOf(pieces) <= MOST_SHARE) continue;
      const each = new Map<Who, number>();
      for (const one of pieces) for (const [who, ms] of one.each) each.set(who, (each.get(who) ?? 0) + ms);
      const [[most] = []] = [...each].toSorted(([, a], [, b]) => b - a);
      const own = Math.max(sum(pieces, "took") - sum(pieces, "late"), sum(pieces, "drawing"));
      this.forget(now);
      return { isOver: true, isOwn: own > (sum(pieces, "passed") * MOST_SHARE) / 3, most };
    }
    // One that was too much may be the first of two.
    return shareOf(this.#pieces.slice(-1)) > MOST_SHARE ? undefined : { isOver: false, isOwn: false };
  }
}

const piece = <Who>(): Piece<Who> => ({ passed: 0, took: 0, drawing: 0, late: 0, each: new Map() });
const sum = (pieces: Piece<unknown>[], what: Counted) => pieces.reduce((all, one) => all + one[what], 0);
const shareOf = (pieces: Piece<unknown>[]) =>
  (sum(pieces, "took") + sum(pieces, "drawing") + sum(pieces, "late")) / sum(pieces, "passed");

/** Milliseconds without trouble until it is tried faster again: twice as many each time that was too early. */
const [SOON, LATEST] = [10_000, 600_000];

export class Pace {
  readonly #first: number;
  #at: number;
  #wait = SOON;
  #since = 0;
  #isTried = false;

  constructor(level: Level) {
    this.#first = level === "calm" ? 2 : 0;
    this.#at = this.#first;
  }

  /** Milliseconds from one frame to the next. */
  get every() {
    return 1000 / PACES[this.#at];
  }
  /** How much more time there is for a frame than at full speed. */
  get room() {
    return PACES[0] / PACES[this.#at];
  }

  /** False when it is the slowest already. */
  slower(now: number): boolean {
    if (this.#isTried) this.#wait = Math.min(this.#wait * 2, LATEST);
    [this.#since, this.#isTried] = [now, false];
    if (this.#at === PACES.length - 1) return false;
    this.#at++;
    return true;
  }

  /** Called when all went well for a while. Whether it is faster from now on. */
  well(now: number): boolean {
    if (this.#at === this.#first || now - this.#since < this.#wait) return false;
    this.#at--;
    [this.#since, this.#isTried] = [now, true];
    return true;
  }

  /** What made it slow is gone. */
  again() {
    [this.#at, this.#wait, this.#isTried] = [this.#first, SOON, false];
  }
}
