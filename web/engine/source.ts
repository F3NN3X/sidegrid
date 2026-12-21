// What a stage is given to draw. The engine asks for nothing itself and knows no address: a display hands it the live ones, a preview
// samples.
import type { WireDo, WireHistory, WireOwnScreen, WireUnits, WireValue } from "../formats/types";

/** The values, as a live connection has them (see values/live.ts). */
export interface Values {
  /** Called with what is held now, and for every change, all of one message before anything else happens. Returns how to stop. */
  listen(name: string, listener: () => void): () => void;
  /** Undefined or null when it isn't known. */
  get(name: string): unknown;
  /** Milliseconds since the value was current. */
  age(name: string): number | undefined;
}

export interface Clock {
  /** Milliseconds since 1970. */
  now(): number;
  /** Calls it each time so many milliseconds have gone. Returns how to stop. */
  every(ms: number, tick: () => void): () => void;
}

/** What stays the same as long as the stage is there. */
export interface Source {
  values: Values;
  clock: Clock;
  /** The readings of a value over the last so many minutes. Undefined when none are kept. It fails when it can be tried again. */
  history(name: string, minutes: number): Promise<WireHistory | undefined>;
  /** There is a value by this name, and `known` says nothing of it. Whoever can find out gives another `known` then. */
  wonder(name: string): void;
  /** A file by the name a screen, a theme or a widget has for it. Undefined when it isn't there. */
  file(name: string): Promise<Blob | undefined>;
  /** Sends a command. False when it wasn't done. */
  run(command: WireDo): Promise<boolean>;
}

/** What is drawn. Another object is another drawing, so the same one is given as long as nothing of it changed. */
export interface Drawn {
  own: WireOwnScreen;
  /** What each value is. */
  known: WireValue[];
  units: WireUnits;
}
