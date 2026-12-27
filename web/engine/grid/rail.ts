// Where everything on a rail lies, in px: one after the other along it, as wide as the rail. Pure.
import type { Page, Pinned, RailItem, RailKey, RailPages, RailStyle, RailWidget } from "../../formats/types";
import type { Box } from "./place";
import { keysOf, pageOver } from "./together";

/** A key for a page, a key of its own, or a widget. `within`: the part of the rail it is scrolled in, the same one for all that are. */
export type Spot = {
  id: string;
  box: Box;
  within?: Box;
} /** `isShown`: it is the one of the page that is shown, or of the page that one is under. */ & (
  | { item: RailPages; page: Page; isShown: boolean }
  | { item: RailKey | RailWidget; page?: undefined; isShown?: undefined }
);

/** Round the keys, and between them, in px of the screen. */
const PAD = 8;
const GAPS = { close: 2, usual: 6, wide: 14 };
/** Keys with small icons are shorter by this. */
const SHORT = 0.8;
/** How long a key with its name on it is, under its icon or beside it, and the shortest a widget gets, against how wide the rail is. */
const [UNDER, BESIDE, SHORTEST] = [1.15, 2.6, 0.7];
/** How long a widget stays until the keys are shorter too: against how long it would be, and at most this against how wide the rail is. */
const [FAIR, ENOUGH] = [0.85, 1.25];
/** No key is shorter than a finger needs, in px of the display, and none is shorter than fingers tell apart while a widget can still give. */
const [FINGER, APART] = [40, 48];

/** The rail runs along the edge it is on, and in place along its longer side. */
export const isDown = ({ edge }: Pick<Pinned, "edge">, { width, height }: Pick<Box, "width" | "height">) =>
  edge ? edge === "left" || edge === "right" : height > width;

interface Part {
  /** What stands there: two keys that are half as wide share one place. None: a space. */
  spots: Omit<Spot, "box">[];
  /** How long it would be, and how short it can be. */
  long: number;
  least: number;
  /** How short it gets while others can still give: a widget while the keys can, and a key while a widget can. */
  fair?: number;
  /** Its keys are half as wide. */
  isHalf?: boolean;
}

const sum = (all: number[]) => all.reduce((a, b) => a + b, 0);
const isKeys = ({ spots: [first] }: Part) => first !== undefined && !("widget" in first.item);

/** The keys that stand together, by their places among the parts, and of those the most. */
function mostKeys(parts: Part[]): number[] {
  const runs = parts.reduce<number[][]>(
    (all, part, i) => {
      if (isKeys(part)) all[all.length - 1].push(i);
      else all.push([]);
      return all;
    },
    [[]],
  );
  return runs.reduce((most, run) => (run.length > most.length ? run : most));
}

/**
 * How long each part is, and the parts that are scrolled when not all have room, with how long the window for those is. First the widgets
 * give what they can spare, then the keys, then each of them again, and then the most keys that stand together are scrolled.
 */
function lengthsOf(
  parts: Part[],
  room: number,
  gap: number,
): { lengths: number[]; scrolled: number[]; window: number } {
  let lengths = parts.map(({ long }) => long);
  const give = (isMine: (part: Part) => boolean, to = (part: Part) => part.least) => {
    const can = parts.map((part, i) => (isMine(part) ? lengths[i] - to(part) : 0));
    const share = Math.min(Math.max(sum(lengths) - room, 0) / Math.max(sum(can), 1), 1);
    lengths = lengths.map((long, i) => long - can[i] * share);
  };
  const isWidget = (part: Part) => !isKeys(part);
  const fairly = ({ fair, least }: Part) => fair ?? least;
  give(isWidget, fairly);
  give(isKeys, fairly);
  give(isWidget);
  give(isKeys);
  const over = sum(lengths) - room;
  if (over <= 0.5) return { lengths, scrolled: [], window: 0 };
  const scrolled = mostKeys(parts);
  const all = sum(scrolled.map((i) => lengths[i])) + gap * (scrolled.length - 1);
  if (scrolled.length > 1 && all - over >= lengths[scrolled[0]]) return { lengths, scrolled, window: all - over };
  // So little room is there on no display, and still nothing lies on anything else.
  const shrink = Math.max(room, 0) / sum(lengths);
  return { lengths: lengths.map((long) => long * shrink), scrolled: [], window: 0 };
}

/** How far the first key is from the end of a rail with round corners, so that its own corner isn't outside of them. */
function endOf(corners: RailStyle["corners"], across: number, pad: number): number {
  const round = corners === "pill" ? across / 2 : Math.min(corners ?? 0, across / 2);
  return round <= pad ? pad : Math.max(pad, round - Math.sqrt(round ** 2 - (round - pad) ** 2));
}

/** What a rail lies in, and what is there beside it. */
interface Around {
  edge: Pinned["edge"];
  style?: RailStyle;
  /** Its corners are as the theme draws them, whatever the style says. */
  isCut?: boolean;
  /** The page that is shown. */
  shown: Page;
  box: Box;
  px: number;
  /** Gives the least height of a widget. */
  least: (widget: string) => number | undefined;
}

/** What stands on it one after the other. `wide`: how much of the rail is for that, and `half` of it for a key that is half as wide. */
function partsOf(
  rail: RailItem[],
  pages: Page[],
  { shown, style = {}, down, px, least, wide, half }: Around & { down: boolean; wide: number; half: number },
): Part[] {
  const own = style.icons === "S" ? SHORT : 1;
  const key = (hasName: boolean | undefined, wide: number) => {
    const usual = wide * (hasName ? (down ? UNDER : BESIDE) : 1);
    const long = Math.max(usual * own, Math.min(FINGER, usual));
    return { long, least: Math.min(FINGER, long), fair: Math.min(APART, long) };
  };
  const over = pageOver(shown, pages);
  const parts: Part[] = [];
  let one: Part | undefined;
  for (const item of rail) {
    // The one before it stands there alone so far.
    const before = one;
    one = undefined;
    if ("space" in item) parts.push({ spots: [], long: 0, least: 0 });
    else if ("pages" in item) {
      const marked = item.which === "together" ? shown : (over ?? shown);
      for (const page of keysOf(item, pages, shown))
        parts.push({
          spots: [{ id: `page ${page.id}`, item, page, isShown: page.id === marked.id }],
          ...key(item.labels, wide),
        });
    } else if ("widget" in item) {
      const short = wide * SHORTEST;
      const long = Math.max((least(item.widget) ?? 0) * px, short);
      parts.push({
        spots: [{ id: item.id, item }],
        long,
        least: short,
        fair: Math.max(Math.min(long * FAIR, wide * ENOUGH), short),
      });
    } else if (!item.half) parts.push({ spots: [{ id: item.id, item }], ...key(item.labels, wide) });
    else if (half < FINGER) {
      // No finger would find it: it has the whole width, and is as low as it can be.
      const long = Math.min(FINGER, wide);
      parts.push({ spots: [{ id: item.id, item }], long, least: long });
    } else if (before) before.spots.push({ id: item.id, item });
    else {
      one = {
        spots: [{ id: item.id, item }],
        long: half,
        least: Math.min(FINGER, half),
        fair: Math.min(APART, half),
        isHalf: true,
      };
      parts.push(one);
    }
  }
  return parts;
}

/** Where all that is on a rail lies, with this page. */
export function spotsOf(rail: RailItem[], pages: Page[], around: Around): Spot[] {
  const { edge, box, px, style = {} } = around;
  const down = isDown({ edge }, box);
  const [length, across] = down ? [box.height, box.width] : [box.width, box.height];
  const [pad, usual] = [Math.min(PAD * px, across * 0.12), GAPS[style.gap ?? "usual"] * px];
  const end = endOf(around.isCut ? undefined : style.corners, across, pad);
  const wide = across - pad * 2;
  const half = (wide - usual) / 2;
  const parts = partsOf(rail, pages, { ...around, down, wide, half });
  const count = parts.filter(({ spots }) => spots.length > 0).length;
  const room = length - end * 2 - usual * Math.max(count - 1, 0);
  const { lengths, scrolled, window } = lengthsOf(parts, room, usual);
  const spaces = parts.length - count;
  const free = scrolled.length === 0 ? Math.max(room - sum(lengths), 0) : 0;
  const spare = spaces > 0 ? free / spaces : 0;
  // What a space doesn't take is before the keys, after them or between them.
  const stand = spaces > 0 ? "start" : (style.stand ?? "start");
  const isSpread = stand === "spread" && count > 1;
  const gap = usual + (isSpread ? free / (count - 1) : 0);
  const begin = stand === "end" ? free : stand === "middle" || (stand === "spread" && !isSpread) ? free / 2 : 0;
  const along = (at: number, long: number, from = 0, wideness = wide): Box =>
    down
      ? { left: box.left + pad + from, top: box.top + at, width: wideness, height: long }
      : { left: box.left + at, top: box.top + pad + from, width: long, height: wideness };
  // A widget has no plate of its own, so its words may go nearer to the edge than a key: a rail is about as wide as one word.
  const wider = (item: Spot["item"], one: Box): Box =>
    down && "widget" in item ? { ...one, left: one.left - pad / 2, width: one.width + pad } : one;
  let at = end + begin;
  let within: Box | undefined;
  return parts.flatMap(({ spots, isHalf }, i) => {
    if (spots.length === 0) {
      at += spare;
      return [];
    }
    const isScrolled = scrolled.includes(i);
    if (isScrolled) within ??= along(at, window);
    const place = (nth: number): Box => {
      if (!isHalf) return along(at, lengths[i]);
      return along(at, lengths[i], spots.length === 1 ? (wide - half) / 2 : nth * (half + usual), half);
    };
    const placed = spots.map(
      (spot, nth) => ({ ...spot, box: wider(spot.item, place(nth)), within: isScrolled ? within : undefined }) as Spot,
    );
    at += lengths[i] + gap;
    // What follows stands after the window, and not after all that is in it.
    if (within && i === scrolled.at(-1)) at = (down ? within.top - box.top : within.left - box.left) + window + gap;
    return placed;
  });
}
