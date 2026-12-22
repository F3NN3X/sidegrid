// What a stage is given to draw. The engine asks for nothing itself and knows no address: a display hands it the live ones, a preview
// samples.
import type { WireDo, WireHistory, WireOwnScreen, WireTheme, WireTouch, WireUnits, WireValue } from "../formats/types";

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

/** A theme by its name, as it was when the screen said its version, with what was chosen for it. */
export interface ThemeAsked {
  use: string;
  version?: string;
  palette?: string;
  options?: Record<string, string | number>;
}

/** What stays the same as long as the stage is there. */
export interface Source {
  values: Values;
  clock: Clock;
  /** The readings of a value over the last so many minutes. Undefined when none are kept. It fails when it can be tried again. */
  history(name: string, minutes: number): Promise<WireHistory | undefined>;
  /** There is a value by this name, and `known` says nothing of it. Whoever can find out gives another `known` then. */
  wonder(name: string): void;
  /** A file by the name a screen, a theme or a widget has for it. Undefined when it isn't there. With `stop` nobody waits for it. */
  file(name: string, stop?: AbortSignal): Promise<Blob | undefined>;
  /** A theme whole, or why nobody can wear it. Undefined when it isn't there. It fails when it can be tried again. */
  theme(asked: ThemeAsked): Promise<WireTheme | { why: string } | undefined>;
  /** A file of a theme by its name in the theme's folder. Undefined when it isn't there. It fails when it can be tried again. */
  themeFile(asked: Pick<ThemeAsked, "use" | "version">, file: string): Promise<Blob | undefined>;
  /** Sends a command. False when it wasn't done. */
  run(command: WireDo): Promise<boolean>;
  /** Says what a finger chose, such as a page. Who decides says when that is shown. False when it can't be. */
  touch(touch: WireTouch): Promise<boolean>;
  /** Somebody has seen this alert. */
  seen(alert: string): Promise<boolean>;
}

/** What is drawn. Another object is another drawing, so the same one is given as long as nothing of it changed. */
export interface Drawn {
  own: WireOwnScreen;
  /** What each value is. */
  known: WireValue[];
  units: WireUnits;
}
