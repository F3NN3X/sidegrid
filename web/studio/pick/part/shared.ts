// Shared parts of the user's own: what of a part may differ from widget to widget, how one is made of it, and how it becomes a part of the
// widget's own again. While one is changed it is a widget with nothing but it, which has its takes beside it. Pure.
import { isShared, type Pieces, placed, replaceShared } from "../../../engine/piece.ts";
import type { Element, IconName, Piece, PieceElement, Take, Widget } from "../../../formats/types.ts";
import { idFor } from "../../files/names.ts";
import { fieldsOf } from "./fields.ts";
import { kindOf, onPart, partsOf, type Spec } from "./parts.ts";
import { typesFor } from "./put.ts";
import { onSeen } from "./still.ts";

/** So many things can differ. */
export const MOST_TAKES = 12;
/** What stands in a file for one of them can be as long. */
const LONGEST = 400;

/** Something in a part that can be another one in each widget. */
export interface Differs {
  type: Take["type"];
  is: string;
  title: string;
  /** It means something only in this widget, so every other one has to say its own. */
  isFixed: boolean;
}
export const keyOf = ({ type, is }: Pick<Differs, "type" | "is">) => `${type} ${is}`;

/** What belongs to the place, and not to what is shared. How much room it takes is said of both. */
const OF_PLACE = ["id", "optional", "if", "drop"];
/** Where people's words stand, with values in braces. */
const WORDS = ["text", "heading", "label", "note", "button"];
const IN_BRACES = [...WORDS, "symbol", "icon", "empty", "letters", "web", "with"];
/** Names that aren't those of a value, or that only a list or a setting can stand for. */
const NEVER = ["do", "sort", "of", "at", "to", "format"];
const LISTS = ["repeat", "table", "timeline"];
const IN_LIST = ["as", "columns", "where", "state", "tap", "hold"];
const HOLDS = ["col", "row", "as", "middle", "columns", "cell"];

type Fields = Record<string, unknown>;
const isFields = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const ofOwnItem = (name: string) => /(^|\{)(item|up)(\.|[}@]|$)|(^|\{)n([}@]|$)/.test(name);
/** Whether it is of the item that the whole part is drawn for. `inside`: in so many lists of the part's own. */
const ofItem = (name: string, inside: number) =>
  (inside === 0 && ofOwnItem(name)) || (inside < 2 && /(^|\{)up\./.test(name));
const isLocal = (name: string, inside: number) => /(^|\{)(set|this)\./.test(name) || ofItem(name, inside);

interface Met extends Pick<Differs, "type" | "is" | "isFixed"> {
  key: string;
  spec: Spec;
}
/** Its take, if it has one. */
type Meet = (met: Met) => string | undefined;

/** The part with a take in the place of whatever `meet` says one for. */
function mapped(view: Spec, isKnown: (name: string) => boolean, meet: Meet): Spec {
  const named = (name: string, key: string, inside: number, spec: Spec) => {
    const isFixed = isLocal(name, inside);
    const isOne = isFixed || (!ofOwnItem(name) && isKnown(name));
    return isOne && name.length <= LONGEST ? meet({ type: "value", is: name, isFixed, key, spec }) : undefined;
  };
  /** What stands in braces: `name`, `name:ago`, `name@max` or `name of name`. */
  const inBraces = (text: string, key: string, inside: number, spec: Spec) => {
    const [, all = "", way = ""] = /^(.*?)(:\w*)?$/s.exec(text) ?? [];
    const each = all.split(" of ").map((one) => {
      const [, name = "", rest = ""] = /^(.*?)(@[\w-]+)?$/s.exec(one) ?? [];
      const id = named(name, key, inside, spec);
      return id ? `take.${id}${rest}` : one;
    });
    return each.join(" of ") + way;
  };
  const written = (text: string, key: string, inside: number, spec: Spec, isWords: boolean): string => {
    if (NEVER.includes(key)) return text;
    if (WORDS.includes(key) && !/[{}]/.test(text)) {
      if (isWords && text.trim() && text.length <= LONGEST) {
        const id = meet({ type: "text", is: text, isFixed: false, key, spec });
        return id ? `{take.${id}}` : text;
      }
      return text;
    }
    if (!IN_BRACES.includes(key) && !/\s/.test(text)) {
      const [, not = "", name = "", rest = ""] = /^(!?)(.*?)(@[\w-]+)?$/.exec(text) ?? [];
      const id = named(name, key, inside, spec);
      return id ? `${not}take.${id}${rest}` : text;
    }
    return text.replace(/\{((?:[^{}]|\{[^{}]*\})*)\}/g, (_, name: string) => `{${inBraces(name, key, inside, spec)}}`);
  };
  const each = (node: unknown, key: string, inside: number, spec: Spec, isWords: boolean): unknown => {
    if (typeof node === "string") return written(node, key, inside, spec, isWords);
    if (Array.isArray(node)) return node.map((one) => each(one, key, inside, spec, isWords));
    if (!isFields(node)) return node;
    const isElement = key === "" || HOLDS.includes(key);
    const own = isElement && kindOf(node) !== undefined ? (node as Spec) : spec;
    const isList = isElement && LISTS.some((kind) => kind in node);
    return Object.fromEntries(
      Object.entries(node).map(([next, one]) => {
        const deeper = isList && IN_LIST.includes(next) ? inside + 1 : inside;
        // What a command is told is a text, whatever each is called there.
        return [next, each(one, key === "with" ? key : next, deeper, own, isElement)];
      }),
    );
  };
  return each(view, "", 0, view, true) as Spec;
}

/** The part without what belongs to its place, and without names: two of the same in one widget would have the same ones. */
function bare(part: Spec): Spec {
  const each = (node: unknown): unknown => {
    if (Array.isArray(node)) return node.map(each);
    if (!isFields(node)) return node;
    const own = Object.entries(node).filter(([key]) => key !== "id" && key !== "optional");
    return Object.fromEntries(own.map(([key, one]) => [key, HOLDS.includes(key) ? each(one) : one]));
  };
  const own = each(part) as Fields;
  return Object.fromEntries(Object.entries(own).filter(([key]) => !OF_PLACE.includes(key))) as Spec;
}

const some = (node: unknown, is: (key: string, value: unknown) => boolean): boolean =>
  typeof node === "object" && node !== null && Object.entries(node).some(([key, one]) => is(key, one) || some(one, is));

/** Whether a part inside this one has a name of its own, or can be hidden on a card. Two of the same in one widget would have the same. */
function hasNamed(part: Spec): boolean {
  const each = (node: unknown, isInside: boolean): boolean => {
    if (Array.isArray(node)) return node.some((one) => each(one, true));
    if (!isFields(node)) return false;
    if (isInside && ("id" in node || "optional" in node)) return true;
    return HOLDS.some((key) => key in node && each(node[key], true));
  };
  return each(part, false);
}

/** What of it can differ. `why`: no shared part can be made of it. */
export function differing(part: Spec, isKnown: (name: string) => boolean): { all: Differs[] } | { why: string } {
  const view = bare(part);
  if (partsOf({ view } as unknown as Widget).some(({ spec }) => isShared(spec)))
    return { why: "There is a shared part in it already. Turn that one into normal parts first." };
  if (hasNamed(part))
    return {
      why: "A part inside it has a name of its own, so that a card can hide it or remember something of it. In a shared part that would be lost.",
    };
  const usesMemory = (key: string, one: unknown) =>
    key === "remember" || (typeof one === "string" && /(^|[{!\s])my\./.test(one));
  if (some(view, usesMemory)) return { why: "It uses what this widget remembers, which other widgets don't have." };
  const found = new Map<string, Differs>();
  const titles = new Set<string>();
  mapped(view, isKnown, (met) => {
    const { type, is, isFixed } = met;
    if (found.has(keyOf(met))) return undefined;
    const title = titleFor(met, titles);
    titles.add(title);
    found.set(keyOf(met), { type, is, title, isFixed });
    return undefined;
  });
  const all = [...found.values()];
  const fixed = new Set(all.filter((one) => one.isFixed).map(keyOf));
  if (fixed.size > MOST_TAKES) return { why: "It uses too much that only this widget has." };
  // What stands where nothing else can stand for it.
  const rest = mapped(view, isKnown, (met) => (fixed.has(keyOf(met)) ? "one" : undefined));
  const isLeft = some(rest, (_, one) => typeof one === "string" && /(^|[{!\s-])(set|this)\./.test(one));
  return isLeft ? { why: "It uses a setting or a command that only this widget has." } : { all };
}

/** As its field is called, with a number when there are several. */
function titleFor({ key, spec, type }: Pick<Met, "key" | "spec" | "type">, had: ReadonlySet<string>): string {
  const fields = fieldsOf(kindOf(spec), spec).flatMap((group) => group.fields);
  const usual = type === "text" ? "Text" : "Value";
  const first =
    type === "value" && WORDS.includes(key) ? usual : (fields.find((one) => one.key === key)?.title ?? usual);
  for (let n = 1; ; n++) {
    const title = n === 1 ? first : `${first} ${n}`;
    if (!had.has(title)) return title;
  }
}

interface Asked {
  title: string;
  icon: IconName | undefined;
  differs: readonly Differs[];
  isKnown: (name: string) => boolean;
}

/** The shared part that is made of this one, and what stands in its place once that is there under `id`. */
export function sharedFrom(part: Spec, { title, icon, differs, isKnown }: Asked) {
  const taken = new Set<string>();
  const ids = new Map<string, string>();
  const given: Record<string, string> = {};
  const takes = differs.map((one): Take => {
    const id = idFor(one.title, taken, one.type);
    taken.add(id);
    ids.set(keyOf(one), id);
    // Of the others each widget has it as it was.
    if (one.isFixed) given[id] = one.is;
    return { id, title: one.title, type: one.type, ...(!one.isFixed && { default: one.is }) };
  });
  const view = mapped(bare(part), isKnown, (met) => ids.get(keyOf(met))) as Element;
  const piece = {
    format: 1,
    title,
    ...(icon && { icon }),
    ...(takes.length > 0 && { takes }),
    view,
  } as Piece;
  const own = Object.fromEntries(Object.entries(part).filter(([key]) => [...OF_PLACE, "grow"].includes(key)));
  const element = (id: string) =>
    ({ piece: id, ...(Object.keys(given).length > 0 && { with: given }), ...own }) as unknown as Spec;
  return { piece, element };
}

/** The same as a part of the widget's own. Undefined: the shared part isn't there. */
export function asNormal(shared: PieceElement, pieces: Pieces): Spec | undefined {
  const { piece, with: given } = shared;
  const view = placed({ piece, with: given } as PieceElement, pieces) as Spec | undefined;
  if (!view) return undefined;
  const { piece: _, with: __, ...own } = shared as PieceElement & Fields;
  if (Object.keys(own).length === 0) return view;
  // Around it, only the place says how much room it takes.
  const isOther = (key: string) =>
    key in view && (key in own ? JSON.stringify((view as Fields)[key]) !== JSON.stringify(own[key]) : key === "grow");
  // It is drawn in a column with what its place has. That is only left out when it changes nothing.
  if ([...OF_PLACE, "grow"].some(isOther)) return { col: [view], ...own } as unknown as Spec;
  return { ...view, ...own } as unknown as Spec;
}

/** The widget with parts of its own wherever it has this shared part. */
export const without = (widget: Widget, id: string, pieces: Pieces): Widget =>
  replaceShared(widget, (one) => (one.piece === id ? (asNormal(one, pieces) ?? one) : one));

/** What one shows that has nothing of its own said: the first value there is, or its own name. */
const sampleOf = ({ type, title }: Take) => (type === "text" ? title : "cpu.load");
/** A new place for it, with something for all that it has to be told. */
export function placeFor(id: string, { takes = [] }: Piece): Spec {
  const lacks = takes.filter((take) => take.default === undefined).map((take) => [take.id, sampleOf(take)]);
  return { piece: id, ...(lacks.length > 0 && { with: Object.fromEntries(lacks) }) } as unknown as Spec;
}

/** Which types of value stand for this one where it is the main one of a part. Undefined: any. */
export function onlyOf({ view }: Pick<Piece, "view">, id: string) {
  const main = partsOf({ view } as Widget).find(({ spec }) => spec[kindOf(spec) ?? ""] === `take.${id}`);
  return main && typesFor(main.spec);
}

// While one is changed

/** A shared part as a widget with nothing but it. */
export type AsWidget = Widget & { takes?: Take[] };
const shown = new WeakMap<Piece, AsWidget>();
/** The same one each time, so a part of it is found again. */
export function asWidget(piece: Piece): AsWidget {
  const had = shown.get(piece);
  if (had) return had;
  const { title, icon, takes, view } = piece;
  const made = { format: 1, title, ...(icon && { icon }), ...(takes && { takes }), view } as AsWidget;
  shown.set(piece, made);
  return made;
}
export function asPiece({ title, icon, takes, view }: AsWidget, before?: Piece): Piece {
  const own = { title, icon, takes: takes?.length ? takes : undefined, view };
  const all = Object.entries({ format: 1, ...before, ...own }).filter(([, one]) => one !== undefined);
  return Object.fromEntries(all) as unknown as Piece;
}
export const takesOf = (widget: Widget): readonly Take[] => (widget as AsWidget).takes ?? [];

/** As it is drawn while it is changed: with what it has when nobody says anything. */
export function drawnAlone(widget: Widget): Widget {
  const { takes: _, ...rest } = widget as AsWidget;
  const piece = asPiece(widget as AsWidget);
  const view = placed(placeFor("it", piece) as unknown as PieceElement, { it: piece });
  return { ...rest, ...(view && { view }) } as Widget;
}

/** Whether this can differ from now on. */
export const canDiffer = (type: Take["type"], value: unknown): value is string =>
  typeof value === "string" &&
  value !== "" &&
  value.length <= LONGEST &&
  !/^!?(take|item|up)\.|^n$/.test(value) &&
  (type === "value" ? !/[{}]/.test(value) : !/\{(take|item|up)\.|\{n[}:]/.test(value));

/**
 * The same with a take for this field of the part that was seen there. `given`: what widgets say already, also for one that was removed: it
 * would be theirs again.
 */
export function withTake(
  seen: Widget,
  at: string,
  key: string,
  type: Take["type"],
  called: string,
  given: readonly string[] = [],
) {
  return (now: Widget): Widget | undefined => {
    const takes = takesOf(now);
    if (takes.length >= MOST_TAKES) return undefined;
    const titles = new Set(takes.map(({ title }) => title));
    let title = called;
    for (let n = 2; titles.has(title); n++) title = `${called} ${n}`;
    const id = idFor(title, new Set([...takes.map((one) => one.id), ...given]), type);
    let was: string | undefined;
    const next = onSeen(seen, at, (spec) => {
      const value = spec[key];
      if (!canDiffer(type, value)) return undefined;
      was = value;
      return { ...spec, [key]: type === "value" ? `take.${id}` : `{take.${id}}` } as Spec;
    })(now);
    if (!next || was === undefined) return undefined;
    return { ...next, takes: [...takes, { id, title, type, default: was }] } as AsWidget;
  };
}

/** The same without this take: what it was as long as nobody said something stands there, in every widget. */
export function withoutTake(now: Widget, id: string): Widget | undefined {
  const takes = takesOf(now);
  const take = takes.find((one) => one.id === id);
  if (!take || take.default === undefined || !now.view) return undefined;
  const view = placed({ piece: "it" } as PieceElement, {
    it: { format: 1, title: "It", takes: [take], view: now.view } as Piece,
  });
  return view && ({ ...now, view, takes: takes.filter((one) => one !== take) } as AsWidget);
}

/** In the place of a part that was seen there. */
export const inPlaceOf = (at: string, kind: string | undefined, to: Spec) => onPart(at, kind, () => to);
