// The readings behind a graph: asked for, and then each new one is put to them.
import type { WireHistory } from "../../formats/types";
import type { Source } from "../source";

/** When, and what was read then. Null: nothing was, from there to the next. */
export type Point = [at: number, value: number | null];

/** The most points a graph has any use for. The server gives no more either. */
const MOST = 600;
/** Milliseconds without a look at the clock after which something is missing: the PC slept. */
const SLEPT = 10_000;
/** Milliseconds until readings that didn't come are asked for again: twice as many each time, up to the last. */
const [SOON, LATE] = [2000, 60_000];

class Past {
  #points: Point[] = [];
  /** How many milliseconds one point stands for. */
  #step: number;

  constructor(span: number) {
    this.#step = Math.max(span / MOST, 1000);
  }

  /** Takes what was kept. `now` is the page's time when it came, which can be another than the server's. */
  take(kept: WireHistory, now: number, times: number) {
    const off = now - kept.to;
    this.#step = Math.max(kept.step, this.#step);
    const before = kept.points.map(([at, , mean]): Point => [Number(at) + off, mean === null ? null : mean * times]);
    const end = before.at(-1)?.[0] ?? Number.NEGATIVE_INFINITY;
    this.#points = [...before, ...this.#points.filter(([at]) => at > end)];
  }

  /** What is read now, and nothing when that isn't known. */
  add(at: number, value: number | null) {
    const last = this.#points.at(-1);
    if (last && at - last[0] < this.#step) {
      if (value !== null) last[1] = value;
    } else if (value !== null || (last && last[1] !== null)) this.#points.push([at, value]);
  }

  /** Nothing is known between the last point and now. A clock that was put back takes with it what came after. */
  gap(now: number) {
    this.#points = this.#points.filter(([at]) => at < now);
    const last = this.#points.at(-1);
    if (last && last[1] !== null) this.#points.push([Math.min(last[0] + this.#step, now), null]);
  }

  /** The points since then, with the one before, where the first line comes from. */
  since(from: number): Point[] {
    const first = this.#points.findIndex(([at]) => at >= from);
    this.#points = first < 0 ? this.#points.slice(-1) : this.#points.slice(Math.max(first - 1, 0));
    return this.#points;
  }
}

/** Several that ask for the same at the same time get one answer. */
export function together(ask: Source["history"]): Source["history"] {
  const waits = new Map<string, ReturnType<Source["history"]>>();
  return (name, minutes, above) => {
    const key = `${name} ${minutes} ${above}`;
    const answer = waits.get(key) ?? ask(name, minutes, above).finally(() => waits.delete(key));
    waits.set(key, answer);
    return answer;
  };
}

/** What is read of a graph's value now. */
interface Now {
  name: string;
  /** Null when there is none, undefined as long as nobody has said. */
  value: number | null | undefined;
  /** What the readings are multiplied by, as the value itself was. */
  times: number;
  isOld: boolean;
}

/** The readings of one value over the last so many minutes, asked for as often as they have to be. */
export class Readings {
  readonly #ask: Source["history"];
  readonly #clock: () => number;
  readonly #came: () => void;
  #past = new Past(0);
  /** What the last question was for. Its answer is the only one that is still wanted. */
  #latest = this.#past;
  #asked = "";
  #drawn = "";
  #looked?: number;
  #again = Number.POSITIVE_INFINITY;
  #failed = 0;

  /** `came` is called when there are other points than the last time. */
  constructor(ask: Source["history"], clock: () => number, came: () => void) {
    this.#ask = ask;
    this.#clock = clock;
    this.#came = came;
  }

  /** The points of the last `minutes` until `to`. */
  read(now: Now, minutes: number, to: number): Point[] {
    // After a time without a connection the readings of that time are asked for too.
    const wanted = now.isOld ? "" : `${now.name} ${minutes}`;
    const hasSlept = Math.abs(to - (this.#looked ?? to)) > SLEPT;
    this.#looked = to;
    if (hasSlept) this.#past.gap(to);
    const drawn = `${now.name} ${minutes}`;
    if (now.isOld && drawn !== this.#drawn) {
      // Nothing is asked for now, and the line of another value isn't this one's.
      this.#past = new Past(minutes * 60_000);
      this.#latest = this.#past;
      this.#drawn = drawn;
    }
    if (wanted && (wanted !== this.#asked || hasSlept || to >= this.#again)) this.#question(now, minutes, wanted);
    this.#asked = wanted;
    // Until the server has said it, nobody knows whether there is one: that is no gap.
    if (now.isOld) this.#past.add(to, null);
    else if (now.value !== undefined) this.#past.add(to, now.value);
    return this.#past.since(to - minutes * 60_000);
  }

  #question({ name, times }: Now, minutes: number, wanted: string) {
    const mine = new Past(minutes * 60_000);
    this.#latest = mine;
    this.#again = Number.POSITIVE_INFINITY;
    // What is drawn stays until the answer is there, unless it's of another value.
    if (wanted !== this.#drawn) {
      this.#past = mine;
      this.#failed = 0;
    }
    this.#drawn = wanted;
    this.#ask(name, minutes).then(
      (kept) => {
        if (this.#latest !== mine) return;
        this.#failed = 0;
        if (!kept) return;
        mine.take(kept, this.#clock(), times);
        this.#past = mine;
        this.#came();
      },
      () => {
        if (this.#latest === mine) this.#again = this.#clock() + Math.min(SOON * 2 ** this.#failed++, LATE);
      },
    );
  }
}
