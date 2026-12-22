// A widget's file as text: how it is written, on which line what stands, and what was typed put on the widget as it is by now. Pure.
import type { Widget } from "../../formats/types.ts";
import type { Change } from "../files/document.ts";
import { diff, put, same } from "../files/parts.ts";

/** As the server writes it. */
export const written = (widget: Widget) => `${JSON.stringify(widget, null, 2)}\n`;

const [NEW_LINE, SPACES] = [10, new Set([9, 10, 13, 32])];

/** The line on which each thing begins, by its place as the checker says it: `view.col[1].gauge`. The text is JSON that can be read. */
export function linesOf(text: string): ReadonlyMap<string, number> {
  const lines = new Map([["", 1]]);
  let [at, line] = [0, 1];
  const space = () => {
    for (; SPACES.has(text.charCodeAt(at)); at++) if (text.charCodeAt(at) === NEW_LINE) line++;
  };
  const string = () => {
    const from = at++;
    while (text[at] !== '"') at += text[at] === "\\" ? 2 : 1;
    return text.slice(from, ++at);
  };
  /** Past all that is in it, up to the sign that ends it. */
  const each = (end: string, one: (number: number) => void) => {
    at++;
    space();
    for (let i = 0; text[at] !== end && at < text.length; i++) {
      one(i);
      space();
      if (text[at] === ",") at++;
      space();
    }
    at++;
  };
  const value = (path: string) => {
    if (text[at] === "{")
      each("}", () => {
        const own = line;
        const key = JSON.parse(string()) as string;
        const inside = path ? `${path}.${key}` : key;
        space();
        at++;
        space();
        value(inside);
        lines.set(inside, own);
      });
    else if (text[at] === "[")
      each("]", (i) => {
        lines.set(`${path}[${i}]`, line);
        value(`${path}[${i}]`);
      });
    else if (text[at] === '"') string();
    else while (at < text.length && !/[\s,\]}]/.test(text[at] as string)) at++;
  };
  space();
  value("");
  return lines;
}

/** Where this stands, or else what it would be in. */
export function lineOf(lines: ReadonlyMap<string, number>, place: string): number {
  const found = lines.get(place);
  if (found !== undefined || place === "") return found ?? 1;
  return lineOf(lines, place.replace(/(^|\.)[^.[]*$|\[[^[]*$/, ""));
}

/** The place of a part, as the checker says it. */
export const placeOfPart = (at: string) => at.replace(/\/(\d+)(?=\/|$)/g, "[$1]").replaceAll("/", ".");

/**
 * What was typed over `base`, on the widget as it is by now. Undefined: somebody changed the same place meanwhile. `isMineFirst`: what was
 * typed goes over that, and undefined is only when a place for it is gone.
 */
export const typedOver =
  (base: Widget, typed: Widget, isMineFirst = false): Change<Widget> =>
  (now) => {
    if (same(base, now)) return typed;
    const { doc, hasOthers, hasGone } = put(diff(base, typed), now, !isMineFirst, !isMineFirst);
    return hasOthers || hasGone ? undefined : doc;
  };
