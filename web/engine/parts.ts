// What a stage is made of, each part of it the same object as before unless it says something else: so only what really changed is built
// again.
import { useMemo, useRef } from "react";
import type { Widget } from "../formats/types";
import type { Item } from "./grid/place";
import { useSame, useSames } from "./same";
import type { Drawn } from "./source";
import { Known } from "./values/known";
import type { Placed } from "./values/names";
import { isOurs } from "./values/personal";
import type { Info } from "./values/reading";

/** What a card is made from. Not where it lies, and not its colours: one that is only moved or painted is not built again. How it
 * is shaped and drawn is in what it wears: see theme/dress.ts. */
const placed = (card: Placed): Placed => {
  const { id, widget, connection, connections, settings, values, hide, layout, title, icon, scale, overflow } = card;
  const { backdrop, opens, tap, hold, swipe } = card;
  const own = { id, widget, connection, connections, settings, values, hide, layout, title, icon, scale, overflow };
  return { ...own, backdrop, opens, tap, hold, swipe };
};

/** What is known of the values, the same object as before unless it says something else. */
export function useKnown({ own, known }: Pick<Drawn, "own" | "known">): Known {
  const infos = useSames<Info>(() => known.map((value) => [value.id, value]), known);
  const values = useSame(own.values);
  return useMemo(() => new Known(infos, values), [infos, values]);
}

/** What there is to draw, each part of it the same object as before unless it says something else. */
export function useParts({ own, units }: Drawn, items: Item[]) {
  return {
    units: useSame(units),
    sent: useSame({ commands: own.commands, connections: own.connections, isForeign: !isOurs(own.name) }),
    widgets: useSames(() => Object.entries(own.widgets as Record<string, Widget>), own),
    cards: useSames(() => items.map(({ card }) => [card.id, placed(card)]), items),
    boxes: useSames(() => items.map(({ card, box }) => [card.id, box]), items),
  };
}

/**
 * A place for each card, and an empty one for each that was there before these and isn't any more, until the next ones come. That one stays
 * where it was among the others: what is still there, such as a rail, is never moved then, and keeps the focus.
 */
export function usePlaces(items: Item[]): { id: string; item?: Item }[] {
  const last = useRef<string[]>([]);
  return useMemo(() => {
    const [before, now] = [last.current, items.map((item) => ({ id: item.card.id, item }))];
    last.current = now.map(({ id }) => id);
    const all: { id: string; item?: Item }[] = [...now];
    let next = all.length;
    for (const id of before.toReversed()) {
      const at = all.findIndex((one) => one.id === id);
      if (at < 0) all.splice(next, 0, { id });
      else next = at;
    }
    return all;
  }, [items]);
}
