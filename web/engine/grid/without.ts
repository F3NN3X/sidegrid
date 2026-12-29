// A page without the cards that aren't shown now. Those that close leave their place to the cards beside them. Pure.
import type { Card } from "../../formats/types";

type At = Card["at"];

/** Of a place, the way it goes and across that: where it begins and how long it is. */
const [ACROSS, DOWN] = [
  { from: 0, size: 2, beside: 1, high: 3 },
  { from: 1, size: 3, beside: 0, high: 2 },
] as const;

/** The cards on one side of the place that can take it: they touch it, and together they are exactly as long as it is. */
function besideOf(place: At, cards: readonly Card[], way: typeof ACROSS | typeof DOWN, isBefore: boolean): Card[] {
  const { from, size, beside, high } = way;
  const [first, last] = [place[beside], place[beside] + place[high]];
  const touching = cards.filter(({ at }) => {
    const isNext = isBefore ? at[from] + at[size] === place[from] : at[from] === place[from] + place[size];
    return isNext && at[beside] < last && at[beside] + at[high] > first;
  });
  const isInside = touching.every(({ at }) => at[beside] >= first && at[beside] + at[high] <= last);
  // They don't lie on each other, so as many cells as the place has are all of them.
  return isInside && touching.reduce((sum, { at }) => sum + at[high], 0) === place[high] ? touching : [];
}

/** The cards with this place taken by those beside it, or undefined when none can: those on the left first, then right, above and below. */
function closed(place: At, cards: readonly Card[]): Card[] | undefined {
  for (const way of [ACROSS, DOWN])
    for (const isBefore of [true, false]) {
      const taking = besideOf(place, cards, way, isBefore);
      if (taking.length === 0) continue;
      return cards.map((card) => {
        if (!taking.includes(card)) return card;
        const at: At = [...card.at];
        at[way.size] += place[way.size];
        if (!isBefore) at[way.from] = place[way.from];
        return { ...card, at };
      });
    }
  return undefined;
}

/** The cards that are shown. Where nobody can take a place, it stays empty. */
export function without(cards: Card[], away: ReadonlySet<string> | undefined): Card[] {
  if (!away || away.size === 0) return cards;
  let shown = cards.filter(({ id }) => !away.has(id));
  let left = cards.filter(({ id, closes }) => closes && away.has(id)).map(({ at }) => at);
  // One place that is taken can let the next one be.
  for (let before = -1; before !== left.length; ) {
    before = left.length;
    left = left.filter((place) => {
      const next = closed(place, shown);
      if (next) shown = next;
      return !next;
    });
  }
  return shown;
}
