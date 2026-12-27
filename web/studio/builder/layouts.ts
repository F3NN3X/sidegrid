// The arrangements of a widget, and when each is used. Pure.
import type { Pick, Widget } from "../../formats/types.ts";
import { put } from "../files/fields.ts";
import { idFor } from "../files/names.ts";
import { inWords } from "../form/words.ts";
import { MOST } from "../pick/part/limits.ts";
import type { Found } from "../pick/value/found.ts";

export const VIEW = "view";
export const calledOf = (id: string) => (id === VIEW ? "The usual one" : inWords(id));
export const arrangementsOf = ({ layouts = {} }: Widget) => [VIEW, ...Object.keys(layouts)];
/** Of a part that stands in it: `view`, or the name of another one. Undefined: it is none of them. */
export const arrangementOf = (at: string) => /^(view)(?:\/|$)|^layouts\/([^/]+)/.exec(at)?.slice(1).find(Boolean);
export const placeOf = (id: string) => (id === VIEW ? VIEW : `layouts/${id}`);

/** What a rule of when can read: something that changes by itself would make the card jump. */
const STILL = { switch: "bool", number: "number", choice: "text", text: "text", time: "time" } as const;
/** The settings that can say when an arrangement is used, as something to choose. `now`: what each of them is. */
export const settingsForPick = ({ settings = [] }: Widget, now: Readonly<Record<string, unknown>>): Found[] =>
  settings.flatMap((setting) => {
    const { type, id, title } = setting;
    // Auto of a list is the row that a value names.
    if (!Object.hasOwn(STILL, type) || (type === "choice" && typeof setting.auto === "string")) return [];
    const words = (one: unknown) =>
      (type === "choice" && setting.options?.find(({ value }) => value === one)?.title) || String(one ?? "");
    const said =
      type === "switch" ? (now[id] ? "On" : "Off") : type === "time" ? "" : [now[id]].flat().map(words).join(", ");
    const from = "This widget’s settings";
    return [{ id: `set.${id}`, label: title, type: STILL[type as keyof typeof STILL], from, isAway: false, now: said }];
  });

/** The size it is used below, in words. */
export function belowInWords({ below }: Pick): string | undefined {
  const { width, height } = below ?? {};
  const all = [width && `narrower than ${width} px`, height && `lower than ${height} px`].filter(Boolean);
  return all.length > 0 ? all.join(" and ") : undefined;
}

const RAILS = { across: "on a rail at the top or the bottom", down: "on a rail at the side" };
/** The rail it is only used on, in words. */
export const railInWords = ({ rail }: Pick): string | undefined => rail && RAILS[rail];

export const withPicks = (widget: Widget, all: readonly Pick[]) =>
  put(widget, "pick", all.length > 0 ? [...all] : undefined) as Widget;

/** Whether each card that `b` is for would get `a` before it. */
const covers = (a: Pick, b: Pick) =>
  !a.if &&
  (!a.rail || a.rail === b.rail) &&
  (["width", "height"] as const).every((side) => (a.below?.[side] ?? Infinity) >= (b.below?.[side] ?? Infinity));

/** Why there can't be one more. Undefined: there can. */
export function whyFull({ layouts = {}, pick = [] }: Widget): string | undefined {
  if (Object.keys(layouts).length >= MOST.arrangements)
    return `A widget has at most ${MOST.arrangements} beside the usual one.`;
  return pick.length >= MOST.picks ? `It can be said at most ${MOST.picks} times when one is used.` : undefined;
}

/** A new one as a copy of another, with when it is used. It stands before the first that would never leave it a card. */
export function addArrangement(widget: Widget, from: string, title: string, when: Omit<Pick, "use">) {
  const { layouts = {}, view, pick = [] } = widget;
  const spec = from === VIEW ? view : layouts[from];
  if (!spec || whyFull(widget)) return undefined;
  const id = idFor(title, new Set([VIEW, ...Object.keys(layouts)]), "layout");
  const own = { ...when, use: id } as Pick;
  const at = pick.findIndex((one) => covers(one, own));
  const next = { ...widget, layouts: { ...layouts, [id]: structuredClone(spec) } };
  return { id, widget: withPicks(next, pick.toSpliced(at < 0 ? pick.length : at, 0, own)) };
}

export function removeArrangement(widget: Widget, id: string): Widget {
  const { layouts = {}, pick = [] } = widget;
  const { [id]: _, ...rest } = layouts;
  const next = put(widget, "layouts", Object.keys(rest).length > 0 ? rest : undefined);
  return pick.some(({ use }) => use === id)
    ? withPicks(
        next,
        pick.filter(({ use }) => use !== id),
      )
    : next;
}
