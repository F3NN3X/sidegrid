// What a stage is given to draw. The engine asks for nothing itself and knows no address: a display hands it the live ones, a preview
// samples.
import type { ComponentType } from "react";
import type {
  WireAnswerAgent,
  WireDo,
  WireFound,
  WireHistory,
  WireOwnScreen,
  WireTheme,
  WireTouch,
  WireUnits,
  WireValue,
} from "../formats/types";
import type { Scope } from "./scope";

/** The values, as a live connection has them (see values/live.ts). */
export interface Values {
  /** Called with what is held now, and for every change, all of one message before anything else happens. Returns how to stop. */
  listen(name: string, listener: () => void): () => void;
  /** Undefined or null when it isn't known. */
  get(name: string): unknown;
  /** Milliseconds since the value was current. */
  age(name: string): number | undefined;
  /** Whether it is from the last time it was on the page, and what it is by now is on its way. Left out: none ever is. */
  isKept?(name: string): boolean;
  /** How a source is doing, by its id. Left out: nobody can say. */
  state?(source: string): string | undefined;
  /** Called when one is doing otherwise. Returns how to stop. */
  onStates?(listener: () => void): () => void;
}

/** What came of something that a finger did. */
export interface Went {
  isDone: boolean;
  /** Why it wasn't done, in a sentence for whoever touched it. */
  why?: string;
  /** It wasn't, because it has to be held or touched twice first. */
  asks?: "hold" | "twice";
  /** With `asks`: what is left to do then, when a part of it was done. */
  again?: (isSure: boolean) => Promise<Went>;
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

/** One file of a font: those of a font have a weight each, or several. */
export interface FontFile {
  /** Another one for each file. */
  file: string;
  /** Such as `400`, or `100 900`. */
  weight: string;
  slant: boolean;
  /** Undefined when it isn't there. It fails when it can be tried again. */
  read(): Promise<Blob | undefined>;
}

export interface Playable {
  address: string;
  /** Left out: that shows when it comes. */
  kind?: "clip" | "pictures";
}

/**
 * How a site is that keeps the user signed in. no: that isn't allowed for it. silent: it can't be reached, and is tried again. elsewhere: it began by going to a
 * site that isn't allowed, such as one to sign in once more. ended: what
 * drew it is gone. failed: this PC can't show one.
 */
export type SiteIs = "no" | "waits" | "there" | "silent" | "elsewhere" | "ended" | "failed";
/** What a site wanted and doesn't get on a display. */
export type SiteRefused = "window" | "download" | "program" | "address" | "signin";

/** Shows sites that keep the user signed in, where there is a way to. */
export interface Sites {
  /** Shows the one of the card that this node is in, in the place of the node. Returns how to end that. */
  keep(node: HTMLElement, told: (is: SiteIs, refused?: SiteRefused) => void): () => void;
  /** Loads the page again that is open there, or its own address after it ended. */
  again(node: HTMLElement): void;
}

/** The search in Spotify, for the card with this id. */
export interface Search {
  /** The device brings a keyboard, or can have one. In a window of the app nobody can type. */
  hasKeyboard: boolean;
  /** What draws it (over/search.tsx). It is loaded for the first touch, and fails when it can't be. */
  panel(): Promise<ComponentType<{ searches: Search; scope: Scope }>>;
  /** What is found, or why nothing came. It is for this display alone. */
  find(card: string, words: string, stop: AbortSignal): Promise<{ found?: WireFound["found"]; why?: string }>;
  /** Plays one that was found, by its uri. */
  play(card: string, uri: string): Promise<Went>;
}

/** What stays the same as long as the stage is there. */
export interface Source {
  values: Values;
  clock: Clock;
  /** The readings of a value over the last so many minutes. Undefined when none are kept. It fails when it can be tried again. */
  history(name: string, minutes: number, above?: number): Promise<WireHistory | undefined>;
  /** There is a value by this name, and `known` says nothing of it. Whoever can find out gives another `known` then. */
  wonder(name: string): void;
  /** A file by the name a screen, a theme or a widget has for it. Undefined when it isn't there. With `stop` nobody waits for it. */
  file(name: string, stop?: AbortSignal): Promise<Blob | undefined>;
  /** For what isn't installed or saved: the server fetches no picture from the internet for that, so nothing is wrong when none comes. */
  isTried?: boolean;
  /** A video by the name a screen has for it, all of it. Undefined when it isn't there. */
  video(name: string, stop: AbortSignal): Promise<Blob | undefined>;
  /**
   * Where a clip or a stream is that a value names, for an element of the browser's that loads it itself. It is good for a moment, so it is
   * asked for each time. Undefined when it isn't there, or when as many play as can. With `stop` its place is free again.
   */
  stream(name: string, stop: AbortSignal): Promise<Playable | undefined>;
  /** What a frame loads for a web page at this address, or why it may not be shown. Undefined where no page is ever loaded. */
  frame(address: string): { src: string } | { why: string } | undefined;
  /** Left out: a site never keeps anybody signed in here. */
  sites?: Sites;
  /** Tells when that can be another answer. Left out: it stays for as long as there is this source. */
  onFrames?(listener: () => void): () => void;
  /** A theme whole, or why nobody can wear it. Undefined when it isn't there. It fails when it can be tried again. */
  theme(asked: ThemeAsked): Promise<WireTheme | { why: string } | undefined>;
  /** A file of a theme by its name in the theme's folder. Undefined when it isn't there. It fails when it can be tried again. */
  themeFile(asked: Pick<ThemeAsked, "use" | "version">, file: string): Promise<Blob | undefined>;
  /** The files of a font of the user's library, by its name there. None: it isn't there. It fails when it can be tried again. */
  font(name: string): Promise<FontFile[]>;
  /** Sends a command, now or never: one that can't go out at once isn't kept. `last`: the page may be closing. */
  run(command: WireDo, last?: boolean): Promise<Went>;
  /** Left out: nothing is searched for here. */
  search?: Search;
  /** Says what a finger chose, such as a page. Who decides says when that is shown. */
  touch(touch: WireTouch): Promise<Went>;
  /** Says what somebody answers to a request of an agent. */
  answer(answer: WireAnswerAgent): Promise<Went>;
  /** The live connection there is, for what is held to it. */
  connection(): string | undefined;
  /** Called when that is lost. Returns how to stop. */
  onLost(listener: () => void): () => void;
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
