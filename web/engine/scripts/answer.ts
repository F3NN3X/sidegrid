// What a widget's script answers, read as a stranger's: held to the same rules as a view in a file, and it may name only what its widget's
// file names. What comes out is its shape, with a mark for each text (slots.ts), and the texts. Pure.
import shapes from "virtual:shapes";
import type { Element } from "../../formats/types";
import { FAR } from "../effects/limits";
import { isMicrophone } from "../values/microphone";
import { pieces } from "../values/names";
import { MOST_PLACES } from "./limits";
import { at, hold, isThing, type Leaf, short, type Thing, type Walk, Wrong } from "./shape";
import { slot } from "./slots";

/** What an answer may name, out of the widget's file and the card. */
export interface Rules {
  /** The values, as `reads` has them. */
  reads: string[];
  draws: string[];
  /** The settings and what the widget remembers, by their ids. */
  set: string[];
  my: string[];
  /** The commands and the screens that its actions have. */
  commands: string[];
  screens: string[];
}

export interface Shaped {
  /** As JSON: the same text is the same shape. */
  shape: string;
  texts: string[];
}

/** One of the places of a drawing, without where it is. */
export interface Placed {
  view?: Element;
  tap?: unknown;
  hold?: unknown;
  on?: string;
}
export type Box = [x: number, y: number, w: number, h: number];

/** The name before the way it is written: this.at:ago, and @max for the highest it was. */
const bare = (name: string) => name.replace(/:\w+$/, "").replace(/@(min|mean|max)$/, "");

/** Throws when the widget's file doesn't have this name. */
function known(name: string, rules: Rules, where: () => string) {
  const [first, ...rest] = bare(name).split(".");
  for (const piece of pieces(name)) if (typeof piece !== "string") known(piece.name, rules, where);
  if (first === "item" || first === "up" || name === "n") return;
  const has = first === "set" ? rules.set : first === "my" ? rules.my : undefined;
  if (has) {
    if (rest.length === 1 && has.includes(rest[0])) return;
    throw new Wrong(`${where()} names ${short(name)}, which the widget doesn't have`);
  }
  const value = bare(name);
  // Up to the first part that is filled in, it has to be one of a list that is read.
  const fixed = value.split("{")[0];
  const reads = isMicrophone(value) ? rules.reads.filter(isMicrophone) : rules.reads;
  if (reads.some((read) => read === value || (read.includes("{") ? value : fixed).startsWith(`${read}.`))) return;
  throw new Wrong(`${where()} shows ${short(name)}, which isn't in "reads"`);
}

/** The names in the braces of a text. */
function inBraces(text: string, rules: Rules, where: () => string) {
  for (const piece of pieces(text))
    if (typeof piece !== "string")
      for (const name of piece.name.replace(/:\w+$/, "").split(" of ")) known(name, rules, where);
}

/** Holds the names in one text to what the widget may name. */
function named({ is, holder, path }: Leaf, rules: Rules) {
  const key = path[path.length - 1];
  const text = (holder as Thing)[key] as string;
  const where = () => at(path);
  if (is === "Template" && key === "screen") {
    const ofSetting = /^\{set\.([a-z0-9-]+)\}$/.exec(text)?.[1];
    if (rules.screens.includes(text) || (ofSetting && rules.set.includes(ofSetting))) return;
    throw new Wrong(`${where()} opens ${short(text)}, which the widget's file doesn't`);
  }
  if (is === "ValueName" && key === "do") {
    if (rules.commands.includes(text)) return;
    throw new Wrong(`${where()} sends ${short(text)}, which no action in the widget's file does`);
  }
  if (is === "ValueName") return known(text.replace(/^!/, ""), rules, where);
  if (is !== "StateWord" && text.includes("{")) inBraces(text, rules, where);
}

const isTouch = (path: Leaf["path"]) => path.some((part) => part === "tap" || part === "hold");
/** Whether another one of it is only another text, and no other shape. */
function isFree({ is, holder, path }: Leaf): boolean {
  const [before, key] = path.slice(-2);
  if ((holder as Thing)[key] === "") return false;
  if (isTouch(path)) return before === "remember";
  // A clock looks its zone up when it is built.
  if (key === "zone") return false;
  return is === "Template" || (is === "StateWord" && key === "state");
}

const NEEDS_TILE = ["tap", "hold", "backdrop"];

/** What the schemas can't say of an element, as the checker says it of a file. */
function together({ elements }: Walk, rules: Rules) {
  const ids = new Set<unknown>();
  for (const { name, is, path } of elements) {
    // The user was told which pages a widget shows, and a script could name any.
    if (name === "web") throw new Wrong(`${at(path)} is a web page, and a script can't show one`);
    if (name === "draw" && !rules.draws.includes(String(is.draw)))
      throw new Wrong(`${at(path)} draws "${short(is.draw)}", which isn't in "draws"`);
    if ((name === "row" || name === "col") && !is.box && NEEDS_TILE.some((key) => Object.hasOwn(is, key)))
      throw new Wrong(`${at(path)} needs "box": "tile" to be touched or given a backdrop`);
    if (is.id !== undefined && ids.has(is.id)) throw new Wrong(`${at(path)} has an id that is there already`);
    ids.add(is.id);
  }
}

/** Holds it to the shape and the names, and takes its texts out of it. */
function shaped(all: unknown, walk: Walk, rules: Rules): Shaped {
  together(walk, rules);
  for (const leaf of walk.leaves) named(leaf, rules);
  const texts = walk.leaves.filter(isFree).map(({ holder, path }, i) => {
    const key = path[path.length - 1];
    const text = (holder as Thing)[key] as string;
    (holder as Thing)[key] = slot(i);
    return text;
  });
  return { shape: JSON.stringify(all), texts };
}

/** Reads a view. Throws what is wrong with it. */
export function readView(answer: unknown, rules: Rules): Shaped {
  const walk: Walk = { leaves: [], elements: [] };
  hold(answer, { $ref: "Element" }, ["view"], walk);
  return shaped(answer, walk, rules);
}

const FIELDS = ["x", "y", "w", "h", "view", "tap", "hold", "on"];

/** Reads the places that a drawing gives back. Throws what is wrong with them. */
export function readPlaces(answer: unknown, name: string, rules: Rules): Shaped & { boxes: Box[] } {
  if (!Array.isArray(answer)) throw new Wrong(`the drawing "${name}" has to give back a list of places`);
  if (answer.length > MOST_PLACES) throw new Wrong(`the drawing "${name}" has more than ${MOST_PLACES} places`);
  const walk: Walk = { leaves: [], elements: [] };
  const boxes: Box[] = [];
  const all = answer.map((place, i): Placed => {
    const path = [name, i];
    if (!isThing(place)) throw new Wrong(`${at(path)} has to be a place`);
    const odd = Object.keys(place).find((key) => !FIELDS.includes(key));
    if (odd !== undefined) throw new Wrong(`${at(path)} has "${short(odd)}", which there isn't`);
    const box = ["x", "y", "w", "h"].map((key) => {
      const px = place[key];
      if (typeof px !== "number" || !Number.isFinite(px)) throw new Wrong(`${at(path)}.${key} has to be a number`);
      return Math.round(Math.min(Math.max(px, key === "w" || key === "h" ? 0 : -FAR), FAR) * 100) / 100;
    });
    boxes.push(box as Box);
    const { x: _, y: __, w: ___, h: ____, ...rest } = place;
    // One that gives null for no view means none.
    for (const [key, $ref] of [
      ["view", "Element"],
      ["tap", "Actions"],
      ["hold", "Actions"],
      ["on", "ColorRole"],
    ])
      if (rest[key] === null) delete rest[key];
      else if (rest[key] !== undefined) hold(rest[key], { $ref }, [...path, key], walk, { holder: rest });
    return rest;
  });
  return { ...shaped(all, walk, rules), boxes };
}

/** The colours a drawing may name. */
export const ROLES: ReadonlySet<unknown> = new Set(shapes.ColorRole.enum);
