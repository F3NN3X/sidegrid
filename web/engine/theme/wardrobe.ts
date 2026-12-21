// The themes a stage wears, and those its other pages will: each is asked for, worked out and kept with its fonts until no page wants it any
// more. A page never waits longer than a second for one. What isn't there by then stands aside for what is worn already, or for Classic when
// that is nothing, and comes when it is there.
import classic from "../../../builtin/themes/classic/theme.json";
import type { Theme, ThemeChanges, WireTheme } from "../../formats/types";
import type { Source, ThemeAsked } from "../source";
import { type Face, wear } from "./fonts";
import { themeSheet } from "./sheet";
import type { Families } from "./text";
import { type Given, type Whole, wholeOf } from "./whole";

const CLASSIC = "sidegrid/classic";
/** Milliseconds a page waits for a theme, and until one that couldn't be asked for is asked for again. */
const [PATIENCE, AGAIN] = [1000, 5000];

/** What a page wants to wear. */
export interface Wanted extends ThemeAsked {
  changes?: ThemeChanges;
  /** A font of the user's library for all text. */
  font?: string;
}

/** What it wears: made once, and another object only when it looks different. */
export interface Outfit {
  key: string;
  use: string;
  whole: Whole;
  families: Families;
  sheet: CSSStyleSheet;
  /** What of it decides how large things are. */
  shape: string;
  /** Nothing of it is waited for any more. */
  isWhole: boolean;
  /** What isn't as somebody wanted it, in a sentence each. */
  said: string[];
}

export const keyOf = (wanted: Wanted) => JSON.stringify(wanted);
const askedOf = ({ use, version, palette, options }: Wanted): ThemeAsked => ({ use, version, palette, options });

/** Calls it when the page has nothing else to do. Gives how to call it off. */
function whenIdle(run: () => void): () => void {
  if (typeof requestIdleCallback === "undefined") {
    const timer = setTimeout(run, 200);
    return () => clearTimeout(timer);
  }
  const asked = requestIdleCallback(run, { timeout: AGAIN });
  return () => cancelIdleCallback(asked);
}

/** One of them, from when it is wanted until it is let go. */
class Entry {
  readonly #wanted: Wanted;
  readonly #key: string;
  readonly #source: Source;
  readonly #changed: () => void;
  #theme: WireTheme | undefined;
  #isKnown = false;
  #hasFonts = false;
  #isLate = false;
  #isOver = false;
  #families = new Map<string, string>();
  /** The faces that came: a font can have several, one for each weight. */
  #faces = new Set<string>();
  #said: string[] = [];
  #leave: (() => void)[] = [];
  #stops = new Set<() => void>();
  #made: { of: string; outfit: Outfit } | undefined;
  #hasBegun = false;
  #isUrgent = false;

  constructor(key: string, wanted: Wanted, source: Source, changed: () => void) {
    [this.#key, this.#wanted, this.#source, this.#changed] = [key, wanted, source, changed];
    // Classic comes with the page, so a display always has something to draw with.
    this.#isKnown = wanted.use === CLASSIC;
    this.#hasFonts = this.#isKnown && wanted.font === undefined;
  }

  /** The page is waiting for it. */
  hurry() {
    this.#begin();
    if (this.#isUrgent) return;
    this.#isUrgent = true;
    if (!this.#isDone) this.#later(PATIENCE, () => this.#late());
  }

  /** Another page wants it, some time. */
  prepare() {
    if (this.#hasBegun || this.#stops.size > 0) return;
    const stop = whenIdle(() => {
      this.#stops.delete(stop);
      this.#begin();
    });
    this.#stops.add(stop);
  }

  close() {
    this.#isOver = true;
    for (const stop of [...this.#stops, ...this.#leave]) stop();
    this.#stops.clear();
  }

  /** What there is of it, or undefined while it is worth waiting for. Until anything of it is there, `worn` is worn on. */
  outfit(worn?: Outfit): Outfit | undefined {
    if (!this.#isDone && !this.#isLate) return undefined;
    if (!this.#isKnown && worn) return worn;
    const of = `${this.#isKnown} ${this.#hasFonts} ${this.#loaded}`;
    if (this.#made?.of === of) return this.#made.outfit;
    this.#made = { of, outfit: this.#make() };
    return this.#made.outfit;
  }

  /** The same for the same faces, whichever came first. */
  get #loaded() {
    return JSON.stringify([...this.#faces].sort());
  }

  get #isDone() {
    return this.#isKnown && this.#hasFonts;
  }

  #late() {
    if (this.#isDone) return;
    this.#isLate = true;
    this.#changed();
  }

  #later(ms: number, run: () => void) {
    const timer = setTimeout(() => {
      this.#stops.delete(stop);
      run();
    }, ms);
    const stop = () => clearTimeout(timer);
    this.#stops.add(stop);
  }

  #begin() {
    if (this.#hasBegun) return;
    this.#hasBegun = true;
    if (!this.#isDone) void this.#run();
  }

  async #run() {
    try {
      if (!this.#isKnown) {
        const theme = await this.#source.theme(askedOf(this.#wanted));
        if (this.#isOver) return;
        this.#isKnown = true;
        if (theme && !("why" in theme)) this.#theme = theme;
        else this.#said.push(`${theme?.why ?? `The theme ${this.#wanted.use} isn't there.`} So this is Classic.`);
        // It was waited for long enough: its fonts can take longer still, or never come.
        if (this.#isLate) this.#changed();
      }
      await this.#dress();
    } catch {
      // Nobody could say now. What came already is kept.
      if (!this.#isOver) this.#later(AGAIN, () => void this.#run());
      return;
    }
    if (this.#isOver) return;
    this.#hasFonts = true;
    // Before the page comes to it, if there is time.
    if (this.#isUrgent) this.#changed();
    else {
      const stop = whenIdle(() => {
        this.#stops.delete(stop);
        this.outfit();
      });
      this.#stops.add(stop);
    }
  }

  #isNoFont(file: string) {
    if (!this.#said.some((line) => line.startsWith(`${file} `)))
      this.#said.push(`${file} is no font, so its text is in the usual one.`);
  }

  /** The fonts it names, as far as the server has them: nothing else is ever asked for by what a theme says. */
  #fonts(): { name: string; file: string; face: Face }[] {
    const { use, version } = this.#wanted;
    const { theme, fonts: files = [] } = this.#theme ?? {};
    const all = Array.isArray(theme?.fonts) ? theme.fonts : [];
    return all.flatMap((one) => {
      if (!files.includes(one?.file)) {
        this.#isNoFont(String(one?.file));
        return [];
      }
      const { name, file, weight, slant } = one;
      const font = `${use} ${version} ${name}`;
      const read = () => this.#source.themeFile({ use, version }, `fonts/${file}`);
      return [{ name, file, face: { key: `${font} ${file} ${weight} ${slant}`, font, weight, slant, read } }];
    });
  }

  /** Loads the fonts it names, all at once. */
  async #dress() {
    const { font } = this.#wanted;
    const faces = this.#fonts();
    if (font !== undefined) {
      const file = `mine/${font}.woff2`;
      const read = () => this.#source.file(file);
      // All text is in it, whatever the theme has for some.
      const names = new Set(["body", "mono", ...faces.map(({ name }) => name)]);
      faces.splice(0, faces.length);
      for (const name of names)
        faces.push({ name, file: font, face: { key: file, font: file, weight: undefined, slant: false, read } });
    }
    const left = this.#leave;
    this.#leave = [];
    const all = faces.map(async ({ name, file, face }) => {
      if (this.#isOver) return;
      const { family, isThere, leave } = wear(face);
      this.#leave.push(leave);
      if (await isThere) {
        this.#families.set(name, family);
        this.#faces.add(`${name} ${file} ${face.weight} ${face.slant}`);
      } else this.#isNoFont(file);
    });
    for (const leave of left) leave();
    const failed = (await Promise.allSettled(all)).find((one) => one.status === "rejected");
    if (failed) throw failed.reason;
  }

  #make(): Outfit {
    const { use, palette, changes } = this.#wanted;
    const isOwn = this.#theme !== undefined || use === CLASSIC;
    const made = (given: Omit<Given, "classic">, families: Families, said: string[]): Outfit => {
      const whole = wholeOf({ classic: classic as unknown as Theme, ...given });
      const { sheet, shape } = themeSheet(whole, families);
      return {
        key: this.#key,
        use,
        whole,
        families,
        sheet,
        shape,
        isWhole: this.#isDone,
        said: [...said, ...whole.said],
      };
    };
    try {
      const own = isOwn ? { theme: this.#theme, palette, changes } : {};
      const outfit = made(own, new Map(this.#families), this.#said);
      // With another face a text is wider, though its name and everything else stay the same.
      return { ...outfit, shape: `${outfit.shape} ${this.#loaded}` };
    } catch (error) {
      // It isn't what a theme is. Nothing of it may leave a display without anything to wear.
      const why = error instanceof Error ? error.message : String(error);
      return made({}, new Map(), [...this.#said, `The theme ${use} can't be worn, so this is Classic: ${why}`]);
    }
  }
}

export class Wardrobe {
  readonly #entries = new Map<string, Entry>();
  /** The themes as they came, for all that only differ in what the user changed. */
  readonly #themes = new Map<string, ReturnType<Source["theme"]>>();
  readonly #source: Source;
  readonly #changed: () => void;

  /** `changed` is called when something that is waited for has come, or is waited for no longer. */
  constructor(source: Source, changed: () => void) {
    this.#changed = changed;
    this.#source = { ...source, theme: (asked) => this.#ask(source, asked) };
  }

  #ask(source: Source, asked: ThemeAsked): ReturnType<Source["theme"]> {
    const key = JSON.stringify(asked);
    const known = this.#themes.get(key) ?? source.theme(asked);
    this.#themes.set(key, known);
    known.catch(() => this.#themes.delete(key));
    return known;
  }

  /** What to wear for this when `worn` is worn now, or undefined while it is worth waiting for. */
  outfit(wanted: Wanted, worn: Outfit | undefined): Outfit | undefined {
    // What is worn can have got another font since.
    const still = worn && (this.#entries.get(worn.key)?.outfit() ?? worn);
    return this.#entry(wanted).outfit(still);
  }

  /** The one that is waited for, those of the other pages, and what is worn now. All others are let go. */
  keep(now: Wanted | undefined, later: Wanted[], worn: string | undefined) {
    if (now) this.#entry(now).hurry();
    for (const one of later) this.#entry(one).prepare();
    const all = [now, ...later].filter((one) => one !== undefined);
    const wanted = new Set([worn, ...all.map(keyOf)]);
    for (const [key, entry] of this.#entries) {
      if (wanted.has(key)) continue;
      this.#entries.delete(key);
      entry.close();
    }
    const asked = new Set(all.map((one) => JSON.stringify(askedOf(one))));
    for (const key of this.#themes.keys()) if (!asked.has(key)) this.#themes.delete(key);
  }

  close() {
    for (const entry of this.#entries.values()) entry.close();
    this.#entries.clear();
    this.#themes.clear();
  }

  #entry(wanted: Wanted): Entry {
    const key = keyOf(wanted);
    const known = this.#entries.get(key) ?? new Entry(key, wanted, this.#source, this.#changed);
    this.#entries.set(key, known);
    return known;
  }
}
