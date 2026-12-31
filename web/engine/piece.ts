// Shared parts of the user's own: a widget of theirs names one, and what is in it is put there before anything is drawn. Whoever comes
// after that sees a widget as any other. `crates/sidegrid-formats/src/piece.rs` does the same for displays, and both are held to one file of
// examples. Pure.
import type { Element, Piece, PieceElement, Take, Widget } from "../formats/types.ts";

export type Pieces = Readonly<Record<string, Piece>>;
type Fields = Record<string, unknown>;

/** So many are filled in in one widget. A small file could say a very large one otherwise. */
const MOST = 200;
/** What every element may have, and so the place of a shared part too. */
const OF_ANY = ["id", "optional", "grow", "if", "drop"];
const MISSING = { text: "Missing shared part", style: "label" } as Element;

export const isFields = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);
export const isShared = (element: unknown): element is PieceElement =>
  isFields(element) && typeof element.piece === "string";

/** Goes to every shared part below this element, and gives the element with what `to` makes of them. The same one when there is none. */
function walk(element: unknown, to: (shared: PieceElement) => unknown): unknown {
  if (!isFields(element)) return element;
  if (isShared(element)) return to(element);
  let next = element;
  const put = (key: string, value: unknown) => {
    if (value !== element[key]) next = { ...next, [key]: value };
  };
  const each = (all: unknown[], one: (child: unknown) => unknown) => {
    const now = all.map(one);
    return now.every((child, i) => child === all[i]) ? all : now;
  };
  for (const key of ["col", "row"]) {
    const all = element[key];
    if (Array.isArray(all))
      put(
        key,
        each(all, (child) => walk(child, to)),
      );
  }
  for (const key of ["as", "middle"]) if (isFields(element[key])) put(key, walk(element[key], to));
  const { columns } = element;
  if (Array.isArray(columns))
    put(
      "columns",
      each(columns, (column) => {
        if (!isFields(column) || !("cell" in column)) return column;
        const cell = walk(column.cell, to);
        return cell === column.cell ? column : { ...column, cell };
      }),
    );
  return next;
}

/** The widget with something else in the place of every shared part. */
export function replaceShared(widget: Widget, to: (shared: PieceElement) => unknown): Widget {
  let next = widget as Widget & Fields;
  if (widget.view) {
    const view = walk(widget.view, to);
    if (view !== widget.view) next = { ...next, view } as typeof next;
  }
  if (widget.layouts) {
    const before = Object.entries(widget.layouts);
    const now = before.map(([name, layout]) => [name, walk(layout, to)] as const);
    if (now.some(([, layout], i) => layout !== before[i]?.[1]))
      next = { ...next, layouts: Object.fromEntries(now) } as typeof next;
  }
  if (widget.details?.view) {
    const view = walk(widget.details.view, to);
    if (view !== widget.details.view) next = { ...next, details: { ...widget.details, view } } as typeof next;
  }
  return next;
}

/** The widget with every shared part in it filled in, to draw it. One that can't be says that it is missing. */
export function filledIn(widget: Widget, pieces: Pieces): Widget {
  let count = 0;
  return replaceShared(widget, (shared) =>
    ++count > MOST ? { ...MISSING } : (placed(shared, pieces) ?? { ...MISSING }),
  );
}

/** The names of the shared parts that it uses, each once. */
export function sharedIn(widget: Widget): string[] {
  const all = new Set<string>();
  replaceShared(widget, (shared) => {
    all.add(shared.piece);
    return shared;
  });
  return [...all];
}

/** What it says itself for them: each shared part with one of its takes. */
export function givenIn(widget: Widget): { piece: string; take: string }[] {
  const all: { piece: string; take: string }[] = [];
  replaceShared(widget, (shared) => {
    for (const take of Object.keys(shared.with ?? {})) all.push({ piece: shared.piece, take });
    return shared;
  });
  return all;
}

/** What stands in the place of this one, as parts of the widget's own. Undefined: it isn't there, or something it needs isn't said. */
export function placed(shared: PieceElement, pieces: Pieces): Element | undefined {
  const piece = Object.hasOwn(pieces, shared.piece) ? pieces[shared.piece] : undefined;
  if (!piece) return undefined;
  const takes: Taken[] = [];
  for (const { id, type, default: usual } of piece.takes ?? []) {
    const given = shared.with && Object.hasOwn(shared.with, id) ? shared.with[id] : undefined;
    const is = given ?? usual;
    if (is === undefined) return undefined;
    takes.push({ id, type, is });
  }
  const view = put(
    walk(piece.view, () => MISSING),
    takes,
  );
  const own = Object.fromEntries(Object.entries(shared).filter(([key]) => OF_ANY.includes(key)));
  return (Object.keys(own).length > 0 ? { col: [view], ...own } : view) as Element;
}

type Taken = Pick<Take, "id" | "type"> & { is: string };

/** A copy each time, so that two places never have the same object. */
function put(value: unknown, takes: readonly Taken[]): unknown {
  if (typeof value === "string") return value.includes("take.") ? written(value, takes) : value;
  if (Array.isArray(value)) return value.map((one) => put(one, takes));
  if (!isFields(value)) return value;
  return Object.fromEntries(Object.entries(value).map(([key, one]) => [key, put(one, takes)]));
}

/**
 * The text with what the takes are. They count where the name of a value stands: as the whole text, or in braces. A text only as the whole of
 * what is in braces: nothing can be said of how words are written.
 */
function written(text: string, takes: readonly Taken[]): string {
  const isName = !/[\s{]/u.test(text);
  let [now, rest, depth] = ["", text, 0];
  while (rest) {
    const isStart = depth === 0 ? isName && (now === "" || now === "!") : now.endsWith("{") || now.endsWith(" of ");
    const [all, id] = (isStart && /^take\.([a-z0-9-]*)/.exec(rest)) || [];
    const take = takes.find((one) => one.id === id);
    if (take && all !== undefined) {
      const after = rest.slice(all.length);
      if (take.type === "value") {
        now += take.is;
        rest = after;
        continue;
      }
      if (now.endsWith("{") && after.startsWith("}")) {
        now = now.slice(0, -1) + take.is;
        rest = after.slice(1);
        depth -= 1;
        continue;
      }
    }
    const next = rest[0] as string;
    if (next === "{") depth += 1;
    else if (next === "}") depth = Math.max(0, depth - 1);
    now += next;
    rest = rest.slice(1);
  }
  return now;
}
