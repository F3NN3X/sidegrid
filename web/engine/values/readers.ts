// What on a stage reads which values. A reader is a function that reads some values and writes what comes out into its own nodes. It
// runs once when it is made, and then only when something it read is another: all of one message in one go. No React, no layout.
import { isResting, onGoesOn } from "../rest";
import type { Clock, Values } from "../source";

/** What a reader looks things up with: what it asked for is what it runs again for. */
export interface Look {
  /** A value of the live connection. */
  live(name: string): unknown;
  /** Something else that can change, such as what a widget remembers. `changed` says when. */
  own(key: string): void;
  /** Whether the value is old: its source stopped, or the connection is lost. */
  isOld(name: string): boolean;
  /** Whether anything read so far is from the last time the page was shown: it is drawn, and nothing begins because of it. */
  isKept?(): boolean;
  /** How a source is doing, by its id: ok, waiting or stopped. */
  state(source: string): string | undefined;
  /** The time. Who asks runs again each second. */
  now(): number;
}

interface Reader {
  run: (look: Look) => void;
  failed: (error: unknown) => void;
  live: Set<string>;
  own: Set<string>;
  ticks: boolean;
}

/** What a reader of how sources are doing waits for. */
const STATES = "sources";

/** Milliseconds after which a value that is no longer kept up looks old. */
const OLD = 5000;

interface Listened {
  readers: Set<Reader>;
  stop: () => void;
  isOld: boolean;
}

export class Readers {
  #values: Values;
  #clock: Clock;
  #live = new Map<string, Listened>();
  #all = new Set<Reader>();
  #waiting = new Set<Reader>();
  #isStarting = false;
  #stopClock: () => void;

  constructor(values: Values, clock: Clock) {
    this.#values = values;
    this.#clock = clock;
    const ends = [
      onGoesOn(() => this.#flush()),
      clock.every(1000, () => this.#tick()),
      values.onStates?.(() => this.changed(STATES)),
    ];
    this.#stopClock = () => {
      for (const end of ends) end?.();
    };
  }

  /** Runs it now, and again whenever something it read changed. `failed` hears of an error in a later run. Returns how to stop. */
  add(run: (look: Look) => void, failed: (error: unknown) => void): () => void {
    const reader: Reader = { run, failed, live: new Set(), own: new Set(), ticks: false };
    this.#all.add(reader);
    try {
      this.#run(reader);
    } catch (error) {
      this.#remove(reader);
      throw error;
    }
    return () => this.#remove(reader);
  }

  /** Runs it with what there is now, and never again. */
  once<T>(run: (look: Look) => T): T {
    let isKept = false;
    return run({
      live: (name) => {
        isKept ||= this.#isKept(name);
        return this.#values.get(name);
      },
      isKept: () => isKept,
      own: () => {},
      isOld: this.#isOld,
      state: (source) => this.#values.state?.(source),
      now: () => this.#clock.now(),
    });
  }

  /** Things that aren't live values are others now. */
  changed(...keys: string[]) {
    const all = new Set(keys);
    for (const reader of this.#all) if ([...reader.own].some((key) => all.has(key))) this.#wake(reader);
  }

  close() {
    this.#stopClock();
    for (const reader of [...this.#all]) this.#remove(reader);
  }

  #run(reader: Reader) {
    const live = new Set<string>();
    const own = new Set<string>();
    reader.ticks = false;
    let isKept = false;
    reader.run({
      live: (name) => {
        live.add(name);
        isKept ||= this.#isKept(name);
        return this.#values.get(name);
      },
      own: (key) => own.add(key),
      isOld: (name) => {
        live.add(name);
        return this.#isOld(name);
      },
      isKept: () => isKept,
      state: (source) => {
        own.add(STATES);
        return this.#values.state?.(source);
      },
      now: () => {
        reader.ticks = true;
        return this.#clock.now();
      },
    });
    reader.own = own;
    const before = reader.live;
    reader.live = live;
    // What it reads now first: a value that stays is never let go in between.
    for (const name of live) if (!before.has(name)) this.#listen(name, reader);
    for (const name of before) if (!live.has(name)) this.#leave(name, reader);
  }

  #isKept = (name: string) => this.#values.isKept?.(name) ?? false;

  #isOld = (name: string) => (this.#values.age(name) ?? 0) > OLD;

  #listen(name: string, reader: Reader) {
    const known = this.#live.get(name);
    if (known) {
      known.readers.add(reader);
      return;
    }
    const listened: Listened = { readers: new Set([reader]), stop: () => {}, isOld: this.#isOld(name) };
    this.#live.set(name, listened);
    // What is held is said at once, and the reader has it already.
    this.#isStarting = true;
    listened.stop = this.#values.listen(name, () => {
      if (!this.#isStarting) for (const one of listened.readers) this.#wake(one);
    });
    this.#isStarting = false;
  }

  #leave(name: string, reader: Reader) {
    const listened = this.#live.get(name);
    listened?.readers.delete(reader);
    if (listened?.readers.size !== 0) return;
    listened.stop();
    this.#live.delete(name);
  }

  #remove(reader: Reader) {
    this.#all.delete(reader);
    this.#waiting.delete(reader);
    for (const name of reader.live) this.#leave(name, reader);
    reader.live = new Set();
  }

  #wake(reader: Reader) {
    // A message says its values one after the other. When it is through, all that read any of them run in one go.
    if (this.#waiting.size === 0) queueMicrotask(() => this.#flush());
    this.#waiting.add(reader);
  }

  #flush() {
    // While the page rests they wait, and all run once when it goes on.
    if (isResting()) return;
    const waiting = [...this.#waiting];
    this.#waiting.clear();
    for (const reader of waiting) {
      if (!this.#all.has(reader)) continue;
      try {
        this.#run(reader);
      } catch (error) {
        this.#remove(reader);
        reader.failed(error);
      }
    }
  }

  #tick() {
    for (const [name, listened] of this.#live) {
      const isOld = this.#isOld(name);
      if (isOld === listened.isOld) continue;
      listened.isOld = isOld;
      for (const reader of listened.readers) this.#wake(reader);
    }
    for (const reader of this.#all) if (reader.ticks) this.#wake(reader);
  }
}
