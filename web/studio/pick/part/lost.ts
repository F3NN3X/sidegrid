// What the user chose on a card and its widget hasn't got any more. The server saves no screen with such a card, so nothing goes from a widget
// before that is said, and then it is taken off the card. Pure.
import type { Card, Screen, Setting, Widget } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import { orNone, put } from "../../files/fields.ts";
import { MINE } from "../../files/names.ts";
import { same } from "../../files/parts.ts";
import { fits, type Item, isItem } from "../../form/settings.ts";

/** Any place on a screen that shows a widget. */
type Placed = Pick<Card, "settings" | "layout" | "hide" | "opens"> & { widget?: string };

/** What of this can be chosen. Undefined: nothing of it. */
export function fitting(setting: Setting, value: unknown): unknown {
  if (value === undefined || !fits(setting, value)) return undefined;
  if (setting.type === "number" && typeof value === "number")
    return value < (setting.min ?? -Infinity) || value > (setting.max ?? Infinity) ? undefined : value;
  if (setting.type === "choice" && setting.options) {
    const has = (one: unknown) => setting.options?.some((option) => option.value === one);
    return Array.isArray(value) ? value.filter(has) : has(value) ? value : undefined;
  }
  if (setting.type !== "list") return value;
  return (value as unknown[]).filter(isItem).map((item) => fittingItem(setting.fields, item));
}
const fittingItem = (fields: readonly Setting[], item: Item): Item =>
  Object.fromEntries(
    Object.entries(item).flatMap(([id, one]) => {
      const field = fields.find((field) => field.id === id);
      const next = field && fitting(field, one);
      return next === undefined ? [] : [[id, next]];
    }),
  );

function* objects(node: unknown): Generator<Record<string, unknown>> {
  if (typeof node !== "object" || node === null) return;
  if (!Array.isArray(node)) yield node as Record<string, unknown>;
  for (const one of Object.values(node)) yield* objects(one);
}

/** The card with only what this widget has. The same one when that is all of it. */
export function fitted<T extends Placed>(card: T, widget: Widget): T {
  const { settings, layout, hide, opens } = card;
  let next: Placed = card;
  if (settings) next = put(next, "settings", orNone(fittingItem(widget.settings ?? [], settings)) as T["settings"]);
  if (layout && layout !== "view" && !Object.hasOwn(widget.layouts ?? {}, layout))
    next = put(next, "layout", undefined);
  if (hide) {
    const has = new Set([...objects(widget)].flatMap(({ id, optional }) => (optional ? [id] : [])));
    const left = hide.filter((id) => has.has(id));
    next = put(next, "hide", left.length > 0 ? left : undefined);
  }
  if (opens) {
    const has = widget.details?.opens?.map(({ id }) => id as string) ?? [];
    next = put(
      next,
      "opens",
      orNone(Object.fromEntries(Object.entries(opens).filter(([id]) => has.includes(id)))) as never,
    );
  }
  return same(next, card) ? card : (next as T);
}

/** The screen with each place that shows this widget as `to` makes it. The same one when that changes nothing. */
export function onCards(screen: Screen, name: string, to: <T extends Placed>(card: T) => T): Screen {
  const one = <T extends object>(card: T): T =>
    "widget" in card && card.widget === name ? to(card as Placed as T) : card;
  const pages = screen.pages.map((page) => ({ ...page, cards: page.cards.map(one) }));
  const pinned = screen.pinned?.map((bar) => one(bar.rail ? { ...bar, rail: bar.rail.map(one) } : bar));
  const next = { ...screen, pages, ...(pinned && { pinned }) } as Screen;
  return same(next, screen) ? screen : next;
}

export interface Loses {
  /** Of `mine/desk` it is `desk`. */
  id: string;
  title: string;
  pages: string[];
}

/** The screens with a card on which something was chosen that this change takes away. What didn't fit before isn't its doing. */
export function losing({ screens }: Pick<Around, "screens">, name: string, before: Widget, after: Widget): Loses[] {
  const isLosing = (card: Placed) => {
    const had = fitted(card, before);
    return fitted(had, after) !== had;
  };
  return [...screens.values()].flatMap(({ name: own, doc }) => {
    if (!doc || !own.startsWith(MINE)) return [];
    const has = (list: readonly Placed[]) => list.some((one) => one.widget === name && isLosing(one));
    const pages = doc.pages.filter(({ cards }) => has(cards)).map(({ id, title }) => title ?? id);
    const pinned: object[] = (doc.pinned ?? []).flatMap((bar) => [bar, ...(bar.rail ?? [])]);
    const isPinned = has(pinned);
    if (isPinned) pages.push("every page");
    return pages.length > 0 ? [{ id: own.slice(MINE.length), title: doc.title, pages }] : [];
  });
}

export const losersInWords = (all: readonly Loses[]) =>
  all.map(({ title, pages }) => `${title} (${pages.join(", ")})`).join(" and ");
