// Whether something has the shape that the format gives it: the schemas of the elements, held against what a script answered. Pure.
import shapes from "virtual:shapes";
import { own } from "../own";
import { DEEPEST, MOST_ELEMENTS } from "./limits";

/** A schema, as far as those of the elements go (tools/shapes.mjs). */
export interface Shape {
  $ref?: string;
  type?: string | string[];
  enum?: unknown[];
  const?: unknown;
  pattern?: string;
  minLength?: number;
  maxLength?: number;
  minimum?: number;
  maximum?: number;
  properties?: Record<string, Shape>;
  required?: string[];
  additionalProperties?: boolean | Shape;
  propertyNames?: Shape;
  minProperties?: number;
  items?: Shape;
  minItems?: number;
  maxItems?: number;
  anyOf?: Shape[];
  oneOf?: Shape[];
}

export type Thing = Record<string, unknown>;
type Path = (string | number)[];

/** A text in it: what the format calls such a one, and where it stands. */
export interface Leaf {
  is: string;
  holder: Thing | unknown[];
  path: Path;
}

/** What was found on the way through it. */
export interface Walk {
  leaves: Leaf[];
  elements: { name: string; is: Thing; path: Path }[];
}

/** Something isn't what it has to be, in words for who wrote the script. */
export class Wrong extends Error {}

export const isThing = (value: unknown): value is Thing =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Where it stands, as somebody would write it: view.col[2].text. */
export const at = (path: Path) =>
  path.map((part, i) => (typeof part === "number" ? `[${part}]` : i > 0 ? `.${short(part)}` : short(part))).join("");
/** A stranger's word, short enough to be said. */
export const short = (text: unknown) => String(text).replace(/\s+/g, " ").slice(0, 60);

const TYPES: Record<string, (value: unknown) => boolean> = {
  string: (value) => typeof value === "string",
  number: (value) => typeof value === "number" && Number.isFinite(value),
  integer: Number.isInteger,
  boolean: (value) => typeof value === "boolean",
  array: Array.isArray,
  object: isThing,
};
const patterns = new Map<string, RegExp>();
function matches(pattern: string, text: string): boolean {
  const known = patterns.get(pattern) ?? new RegExp(pattern, "u");
  patterns.set(pattern, known);
  return known.test(text);
}

/** Holds one value to one shape, and notes the texts and elements in it. Throws what is wrong. */
export function hold(value: unknown, shape: Shape, path: Path, walk: Walk, given: Partial<Leaf> = {}): void {
  const ways = shape.anyOf ?? shape.oneOf;
  if (shape.$ref === "Element") element(value, path, walk);
  else if (shape.$ref) {
    notOld(value, shape.$ref, path);
    hold(value, shapes[shape.$ref], path, walk, { ...given, is: shape.$ref });
  } else if (ways) oneOf(value, ways, path, walk, given);
  else one(value, shape, path, walk, given);
}

/** The same for a shape that is of no other. */
function one(value: unknown, shape: Shape, path: Path, walk: Walk, given: Partial<Leaf>) {
  const no = (why: string): never => {
    throw new Wrong(`${at(path)} ${why}`);
  };
  const types = [shape.type ?? []].flat();
  if (types.length > 0 && !types.some((type) => TYPES[type](value))) no(`has to be ${types.join(" or ")}`);
  if (shape.const !== undefined && value !== shape.const) no(`has to be ${JSON.stringify(shape.const)}`);
  if (shape.enum && !shape.enum.includes(value)) no(`can't be "${short(value)}"`);
  if (typeof value === "string") {
    if (value.length > (shape.maxLength ?? Number.POSITIVE_INFINITY)) no("is too long");
    if (value.length < (shape.minLength ?? 0) || (shape.pattern && !matches(shape.pattern, value)))
      no(`can't be "${short(value)}"`);
    if (given.holder) walk.leaves.push({ is: given.is ?? "", holder: given.holder, path });
  } else if (typeof value === "number") {
    if (value < (shape.minimum ?? -Infinity) || value > (shape.maximum ?? Infinity)) no(`can't be ${value}`);
  } else if (Array.isArray(value)) {
    if (value.length < (shape.minItems ?? 0) || value.length > (shape.maxItems ?? MOST_ELEMENTS))
      no(`can't have ${value.length} parts`);
    for (const [i, part] of value.entries()) hold(part, shape.items ?? {}, [...path, i], walk, { holder: value });
  } else if (isThing(value)) fields(value, shape, path, walk);
}

function fields(value: Thing, shape: Shape, path: Path, walk: Walk) {
  const keys = Object.keys(value);
  for (const key of shape.required ?? [])
    if (!Object.hasOwn(value, key)) throw new Wrong(`${at(path)} has no "${key}"`);
  if (keys.length < (shape.minProperties ?? 0)) throw new Wrong(`${at(path)} has too little in it`);
  for (const key of keys) {
    if (shape.propertyNames) hold(key, shape.propertyNames, [...path, key], walk);
    const more = shape.additionalProperties;
    const field = own(shape.properties, key) ?? (typeof more === "object" ? more : undefined);
    if (!field) throw new Wrong(`${at(path)} has "${short(key)}", which there isn't`);
    hold(value[key], field, [...path, key], walk, { holder: value });
  }
}

/** What was called something else before 2, by what it is in. Whoever wrote a script then finds the word to change. It goes out when no beta is left that has them. */
const BEFORE: Record<string, Record<string, string>> = {
  Action: { set: "remember" },
  Meter: { hold: "linger", scale: "axis" },
  Spectrum: { hold: "linger" },
  Web: { every: "minutes" },
  Share: { by: "of" },
  Clock: { seconds: "showSeconds" },
};

class Old extends Wrong {}

function notOld(value: unknown, is: string, path: Path) {
  if (!isThing(value)) return;
  for (const [old, now] of Object.entries(own(BEFORE, is) ?? {}))
    if (Object.hasOwn(value, old)) throw new Old(`${at(path)} has "${old}", which is called "${now}" since Sidegrid 2`);
}

/** The first of them that fits, and what is wrong with the one that came nearest. */
function oneOf(value: unknown, ways: Shape[], path: Path, walk: Walk, given: Partial<Leaf>) {
  let nearest: Error | undefined;
  for (const way of ways) {
    const tried: Walk = { leaves: [], elements: walk.elements };
    const had = walk.elements.length;
    try {
      hold(value, way, path, tried, given);
      walk.leaves.push(...tried.leaves);
      return;
    } catch (error) {
      if (!(error instanceof Wrong) || error instanceof Old) throw error;
      walk.elements.length = had;
      nearest ??= error;
    }
  }
  throw nearest ?? new Wrong(`${at(path)} isn't known`);
}

/** The element each word begins. */
const KINDS = new Map(
  (shapes.Element.oneOf ?? []).map(({ $ref = "" }) => [$ref.charAt(0).toLowerCase() + $ref.slice(1), $ref]),
);

function element(value: unknown, path: Path, walk: Walk) {
  if (!isThing(value)) throw new Wrong(`${at(path)} has to be an element`);
  const name = Object.keys(value).find((key) => KINDS.has(key));
  if (!name) throw new Wrong(`${at(path)} is no element there is: it has "${short(Object.keys(value)[0] ?? "")}"`);
  walk.elements.push({ name, is: value, path });
  if (walk.elements.length > MOST_ELEMENTS) throw new Wrong(`it has more than ${MOST_ELEMENTS} elements`);
  // Each lies in a field of the one round it, and most in a list there.
  if (path.length > DEEPEST * 2) throw new Wrong("its elements lie too deep in each other");
  const kind = KINDS.get(name) as string;
  notOld(value, kind, path);
  fields(value, shapes[kind], path, walk);
}
