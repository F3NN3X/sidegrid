// The themes a stage wears, and those its other pages will: each is asked for, worked out and kept with its fonts until no page wants it any
// more. A page never waits longer than a second for one. What isn't there by then stands aside for what is worn already, or for Classic when
// that is nothing, and comes when it is there.
import classic from "../../../builtin/themes/classic/theme.json";
import type { Theme, ThemeChanges, WireTheme } from "../../formats/types";
import type { FontFile, Source, ThemeAsked } from "../source";
import { asPicture } from "./drawing";
import { type Face, wear } from "./fonts";
import { Kit } from "./kit";
import { type Pictures, within } from "./paint";
import { asUrl, type Held, held, keyOf as keyOfPicture, namedIn } from "./pictures";
import { themeSheet } from "./sheet";
import { type Families, MONO, OF_LIBRARY } from "./text";
import { type Given, type Whole, wholeOf } from "./whole";

const CLASSIC = "sidegrid/classic";
/** Milliseconds a page waits for a theme, and until one that couldn't be asked for is asked for again. */
const [PATIENCE, AGAIN] = [1000, 5000];
/** Milliseconds until the user's library is asked again for a font: it can be deleted there, and put back. */
const LOOK = 60_000;

/** The most pictures a theme has, each strength of one counted, and how many px all of them have together. */
const [MOST_PICTURES, MOST_PIXELS] = [32, 40_000_000];

/** What a page wants to wear. */
export interface Wanted extends ThemeAsked {
  changes?: ThemeChanges;
  /** A font of the user's library for all text, before the one in `changes`. */
  font?: string;
  /** Nothing glows on its graphs. */
  isMatt?: boolean;
}

/** What it wears: made once, and another object only when it looks different. */
export interface Outfit {
  /** Another number for each. */
  id: number;
  key: string;
  use: string;
  whole: Whole;
  families: Families;
  /** Its drawings and icons. */
  kit: Kit;
  /** Its pictures, and its drawings as pictures. */
  pictures: Pictures;
  sheet: CSSStyleSheet;
  /** What of it decides how large things are. */
  shape: string;
  /** Nothing of it is waited for any more. */
  isWhole: boolean;
  /** What isn't as somebody wanted it, in a sentence each. */
  said: string[];
}

/** The fonts of the user's library that parts were given, by their names there. */
const ownFonts = ({ changes }: Wanted): string[] => {
  const all = Object.values(changes?.styles ?? {}).map((style) => style?.text?.font);
  return [...new Set(all.flatMap((font) => (font?.startsWith(OF_LIBRARY) ? [font.slice(OF_LIBRARY.length)] : [])))];
};

/** Those that all text was given. The first one that is there is taken. */
const fontsOfAll = ({ font, changes }: Wanted): string[] => [font, changes?.font].filter((one) => one !== undefined);
const libraryFonts = (wanted: Wanted) => [...new Set([...fontsOfAll(wanted), ...ownFonts(wanted)])];

/** A file of a font, by the name it has in the theme. */
interface Named {
  name: string;
  file: string;
  face: Face;
}

/** Waits for all of them, and says whether any was right. It fails when one did. */
async function anyOf(all: Promise<boolean>[]): Promise<boolean> {
  const done = await Promise.allSettled(all);
  const failed = done.find((one) => one.status === "rejected");
  if (failed) throw failed.reason;
  return done.some((one) => one.status === "fulfilled" && one.value);
}

/** As engine.css has it. */
const USUAL = '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';

let last = 0;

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

/** Where a gauge that is drawn has its texts: they are other sizes with another one. */
const gaugesOf = ({ elements }: Whole, kit: Kit) => {
  const count = Array.isArray(elements.gauge?.vary) ? elements.gauge.vary.length : 1;
  return JSON.stringify(Array.from({ length: count }, (_, i) => [...(kit.gauge(() => i)?.slots ?? [])]));
};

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
  /** The fonts of the user's library that aren't there. */
  #gone = new Set<string>();
  #pictures = new Map<string, Held>();
  #said: string[] = [];
  #leave: (() => void)[] = [];
  /** Has the page have its fonts. With each that comes the browser lays all of it out, so they come together. */
  #show: (() => void)[] = [];
  #stops = new Set<() => void>();
  #made: { of: string; outfit: Outfit } | undefined;
  #hasBegun = false;
  #isUrgent = false;

  constructor(key: string, wanted: Wanted, source: Source, changed: () => void) {
    [this.#key, this.#wanted, this.#source, this.#changed] = [key, wanted, source, changed];
    // Classic comes with the page, so a display always has something to draw with.
    this.#isKnown = wanted.use === CLASSIC;
    this.#hasFonts = this.#isKnown && libraryFonts(wanted).length === 0;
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
    for (const { leave } of this.#pictures.values()) leave();
    this.#pictures.clear();
  }

  /** What there is of it, or undefined while it is worth waiting for. Until anything of it is there, `worn` is worn on. */
  outfit(worn?: Outfit): Outfit | undefined {
    if (!this.#isDone && !this.#isLate) return undefined;
    if (!this.#isKnown && worn) return worn;
    const of = this.#there;
    if (this.#made?.of === of) return this.#made.outfit;
    this.#made = { of, outfit: this.#make() };
    return this.#made.outfit;
  }

  /** Another one when more of it is there, or less. */
  get #there() {
    return `${this.#isKnown} ${this.#hasFonts} ${this.#loaded} ${this.#pictures.size}`;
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
    const before = this.#there;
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
      await Promise.all([this.#dress(), this.#hang()]);
    } catch {
      // Nobody could say now. What came already is kept, and worn when the page waits no longer.
      if (this.#isOver) return;
      this.#later(this.#hasFonts ? LOOK : AGAIN, () => void this.#run());
      if (this.#isLate) this.#changed();
      return;
    }
    if (this.#isOver) return;
    this.#hasFonts = true;
    if (libraryFonts(this.#wanted).length > 0) this.#later(LOOK, () => void this.#run());
    if (this.#there === before) return;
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
  #fonts(): Named[] {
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

  /** Loads the fonts it names, all at once. A font of the user's library takes the place of the theme's only when it is there. */
  async #dress() {
    const own = new Map<string, FontFile[]>();
    const ask = async (font: string) => own.set(font, await this.#source.font(font));
    await Promise.all(libraryFonts(this.#wanted).map(ask));
    if (this.#isOver) return;
    const [families, faces] = [new Map<string, string>(), new Set<string>()];
    const before = this.#leave;
    [this.#leave, this.#show] = [[], []];
    /** Whether any of these is there. */
    const load = (fonts: Named[], isNone = (_file: string) => {}) => {
      const all = fonts.map(async ({ name, file, face }) => {
        if (this.#isOver) return false;
        const { family, isThere, show, leave } = wear(face, { isLater: true });
        this.#leave.push(leave);
        this.#show.push(show);
        if (!(await isThere)) {
          isNone(file);
          return false;
        }
        // The outfit names it already: nothing is made again only because it came.
        if (this.#made) show();
        // Letters that it doesn't have are as they are without it.
        const whole = `${family}, ${name === "mono" ? MONO : USUAL}`;
        const own = `${name} ${file} ${face.weight} ${face.slant}`;
        // Each is worn as it comes, when the page waits no longer. What isn't there any more goes at the end.
        for (const all of [families, this.#families]) all.set(name, whole);
        for (const all of [faces, this.#faces]) all.add(own);
        return true;
      });
      return anyOf(all);
    };
    const gone = new Set<string>();
    const mine = async (font: string, names: string[]) => {
      const files = own.get(font) ?? [];
      const isThere = await load(
        files.flatMap(({ file, weight, slant, read }) => {
          const face = { key: `mine/${font} ${file} ${weight} ${slant}`, font: `mine/${font}`, weight, slant, read };
          return names.map((name) => ({ name, file, face }));
        }),
      );
      if (!isThere) gone.add(font);
      return isThere;
    };
    const ofAll = async () => {
      // All text is in it, whatever the theme has for some. What the user gave a part of its own keeps that.
      const fonts = this.#fonts();
      const names = [...new Set(["body", "mono", ...fonts.map(({ name }) => name)])];
      for (const font of fontsOfAll(this.#wanted)) if (await mine(font, names)) return true;
      return load(fonts, (file) => this.#isNoFont(file));
    };
    try {
      await anyOf([ofAll(), ...ownFonts(this.#wanted).map((font) => mine(font, [`${OF_LIBRARY}${font}`]))]);
      [this.#families, this.#faces, this.#gone] = [families, faces, gone];
    } finally {
      for (const leave of before) leave();
    }
  }

  /** Loads the pictures it names, as far as the server has them. One after the other: each takes much room while it is made. */
  async #hang() {
    const { use, version, changes } = this.#wanted;
    const { theme, images = [] } = this.#theme ?? {};
    const say = (line: string) => {
      if (!this.#said.includes(line)) this.#said.push(line);
    };
    for (const one of namedIn(theme, changes)) {
      const [key, { image, alpha }] = [keyOfPicture(one), one];
      if (this.#isOver) return;
      if (this.#pictures.has(key)) continue;
      const pixels = [...this.#pictures.values()].reduce((sum, one) => sum + one.pixels, 0);
      if (this.#pictures.size >= MOST_PICTURES || pixels >= MOST_PIXELS) {
        say("The theme has more pictures than there is room for, so the last ones aren't there.");
        return;
      }
      const file = images.includes(image)
        ? await this.#source.themeFile({ use, version }, `images/${image}`)
        : undefined;
      const found = await held(file, { alpha, isChecked: true });
      if (!found) say(`${image} is no picture, so what is under it is seen.`);
      else if (this.#isOver) found.leave();
      else this.#pictures.set(key, found);
    }
  }

  #picturesOf(whole: Whole, kit: Kit): Pictures {
    const drawn = new Map<string, string | undefined>();
    return (layer) => {
      const alpha = within(layer.alpha ?? 1, 0, 1) ?? 1;
      if ("image" in layer) {
        const found = this.#pictures.get(keyOfPicture({ image: layer.image, alpha }));
        return found && asUrl(found);
      }
      const key = `${layer.drawing} ${alpha}`;
      const drawing = kit.own(layer.drawing);
      if (drawing && !drawn.has(key)) drawn.set(key, asPicture(drawing, whole.palette, ["normal"], { alpha }));
      return drawn.get(key);
    };
  }

  /** What the user changed. A part whose font isn't there has the one the theme has for it. */
  #changes(): ThemeChanges | undefined {
    const { changes } = this.#wanted;
    if (!changes?.styles) return changes;
    const styles = Object.entries(changes.styles).map(([part, style]) => {
      const { font, ...text } = style?.text ?? {};
      const isThere = !font?.startsWith(OF_LIBRARY) || this.#families.has(font);
      return [part, isThere ? style : { ...style, text }];
    });
    return { ...changes, styles: Object.fromEntries(styles) };
  }

  #make(): Outfit {
    // Before anything of it is made: its digits are measured for that.
    for (const show of this.#show) show();
    const { use, palette, isMatt } = this.#wanted;
    const changes = this.#changes();
    const isOwn = this.#theme !== undefined || use === CLASSIC;
    const gone = [...this.#gone].map((font) => `The font ${font} isn't in the library, so it is as without it.`);
    const made = (given: Omit<Given, "classic">, families: Families, said: string[]): Outfit => {
      const whole = wholeOf({ classic: classic as unknown as Theme, isMatt, ...given });
      const kit = new Kit(whole);
      const pictures = this.#picturesOf(whole, kit);
      const { sheet, shape } = themeSheet(whole, families, pictures);
      return {
        id: ++last,
        key: this.#key,
        use,
        whole,
        families,
        kit,
        pictures,
        sheet,
        shape: `${shape} ${gaugesOf(whole, kit)}`,
        isWhole: this.#isDone,
        said: [...said, ...gone, ...whole.said, ...kit.said],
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
