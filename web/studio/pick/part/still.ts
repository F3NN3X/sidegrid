// Where a part of a widget is by now, when somebody else changed the file since it was seen. A part has no id, so it is known by what it is
// and by what is beside it. Pure.
import type { Widget } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { same } from "../../files/parts.ts";
import { kindOf, onPart, partAt, partsOf, type Spec } from "./parts.ts";

type Fields = Record<string, unknown>;
const isFields = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);
const isOneKind = (a: unknown, b: unknown) => isFields(a) && isFields(b) && kindOf(a) === kindOf(b);
const placesOf = (list: readonly unknown[], one: unknown) => [...list.keys()].filter((i) => same(list[i], one));

/** Whether they have a field in common, or something that is in both. */
const isAlike = (a: unknown, b: unknown) =>
  isFields(a) &&
  isFields(b) &&
  Object.entries(a).some(([key, one]) => {
    const other = b[key];
    return Array.isArray(one) && Array.isArray(other)
      ? one.some((x) => other.some((y) => same(x, y)))
      : same(one, other);
  });

/** Where this one of a list is now. Undefined: it is gone, or it can't be told apart from another one. */
function numberNow(before: readonly unknown[], at: number, now: readonly unknown[]): number | undefined {
  const one = before[at];
  /** Those that are there once, before and now. */
  const known = [...before.keys()].flatMap((from) => {
    const [to, ...more] = placesOf(now, before[from]);
    return to !== undefined && more.length === 0 && placesOf(before, before[from]).length === 1 ? [{ from, to }] : [];
  });
  // Several that are the same, and there are as many now: they are still in their order.
  const [had, there] = [placesOf(before, one), placesOf(now, one)];
  if (had.length === there.length) return there[had.indexOf(at)];
  // All others are where they were, so this one is too, whatever was changed in it.
  if (before.length === now.length && known.every(({ from, to }) => from === to))
    return isOneKind(one, now[at]) ? at : undefined;
  // One of them went or came, and nobody can tell which.
  if (had.length > 1 || there.length > 0) return undefined;
  const isLeft = (which: "from" | "to") => (i: number) => !known.some((pair) => pair[which] === i);
  const fits = (a: unknown, b: unknown) => isOneKind(a, b) && isAlike(a, b);
  const [to, ...more] = [...now.keys()].filter(isLeft("to")).filter((i) => fits(one, now[i]));
  if (to === undefined || more.length > 0) return undefined;
  const rivals = [...before.keys()].filter(isLeft("from")).filter((i) => fits(before[i], now[to]));
  return rivals.length === 1 ? to : undefined;
}

/** Where the part that stood there in `before` stands in `now`. Undefined: it is gone, or nobody can tell which one it is. */
export function placeNow(before: Widget, at: string, now: Widget): string | undefined {
  if (before === now) return at;
  const part = partAt(before, at);
  if (!part) return undefined;
  const sameIn = (widget: Widget) => partsOf(widget).filter(({ spec }) => same(spec, part.spec));
  // As it was, and there once: it can also be in something else now.
  const [found, ...more] = sameIn(now);
  if (found && more.length === 0 && sameIn(before).length === 1) return found.at;
  let [old, here]: unknown[] = [before, now];
  const way: string[] = [];
  for (const step of at.split("/")) {
    let next: string | number | undefined = step;
    if (Array.isArray(old)) next = Array.isArray(here) ? numberNow(old, Number(step), here) : undefined;
    if (next === undefined) return undefined;
    [old, here] = [(old as Fields)[step], (here as Fields | undefined)?.[next]];
    way.push(String(next));
  }
  return isOneKind(old, here) ? way.join("/") : undefined;
}

/** Changes a part as it was seen at this place in `seen`, wherever it is by the time that is done. */
export const onSeen =
  (seen: Widget, at: string, to: (spec: Spec) => Spec | undefined): Change<Widget> =>
  (widget) => {
    const [place, part] = [placeNow(seen, at, widget), partAt(seen, at)];
    return place !== undefined && part ? onPart(place, kindOf(part.spec), to)(widget) : undefined;
  };
