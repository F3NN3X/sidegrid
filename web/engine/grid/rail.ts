// Where everything on a rail lies, in px: one after the other along it, as wide as the rail. Pure.
import type { Page, Pinned, RailItem, RailKey, RailPages, RailWidget } from "../../formats/types";
import type { Box } from "./place";

/** A key for a page, a key of its own, or a widget. `within`: the part of the rail it is scrolled in, the same one for all that are. */
export type Spot = { id: string; box: Box; within?: Box } & (
  | { item: RailPages; page: Page }
  | { item: RailKey | RailWidget; page?: undefined }
);

/** Round the keys and between them, in px of the screen. */
const [PAD, GAP] = [8, 6];
/** How long a key with its name on it is, under its icon or beside it, and the shortest a widget gets, against how wide the rail is. */
const [UNDER, BESIDE, SHORTEST] = [1.15, 2.6, 0.7];
/** No key is shorter than a finger needs, in px of the display. */
const FINGER = 40;

/** The rail runs along the edge it is on, and in place along its longer side. */
export const isDown = ({ edge }: Pick<Pinned, "edge">, { width, height }: Pick<Box, "width" | "height">) =>
  edge ? edge === "left" || edge === "right" : height > width;

interface Part {
  spot?: Omit<Spot, "box">;
  /** How long it would be, and how short it can be. */
  long: number;
  least: number;
}

const sum = (all: number[]) => all.reduce((a, b) => a + b, 0);

/** The keys that stand together, by their places among the parts, and of those the most. */
function mostKeys(parts: Part[]): number[] {
  const runs = parts.reduce<number[][]>(
    (all, { spot }, i) => {
      if (spot && !("widget" in spot.item)) all[all.length - 1].push(i);
      else all.push([]);
      return all;
    },
    [[]],
  );
  return runs.reduce((most, run) => (run.length > most.length ? run : most));
}

/**
 * How long each part is, and the parts that are scrolled when not all have room, with how long the window for those is. First the widgets
 * give, then the keys, and then the most keys that stand together are scrolled.
 */
function lengthsOf(
  parts: Part[],
  room: number,
  gap: number,
): { lengths: number[]; scrolled: number[]; window: number } {
  let lengths = parts.map(({ long }) => long);
  const give = (isMine: (part: Part) => boolean) => {
    const can = parts.map((part, i) => (isMine(part) ? lengths[i] - part.least : 0));
    const share = Math.min(Math.max(sum(lengths) - room, 0) / Math.max(sum(can), 1), 1);
    lengths = lengths.map((long, i) => long - can[i] * share);
  };
  const isKey = ({ spot }: Part) => spot !== undefined && !("widget" in spot.item);
  give((part) => !isKey(part));
  give(isKey);
  const over = sum(lengths) - room;
  if (over <= 0.5) return { lengths, scrolled: [], window: 0 };
  const scrolled = mostKeys(parts);
  const all = sum(scrolled.map((i) => lengths[i])) + gap * (scrolled.length - 1);
  if (scrolled.length > 1 && all - over >= lengths[scrolled[0]]) return { lengths, scrolled, window: all - over };
  // So little room is there on no display, and still nothing lies on anything else.
  const shrink = Math.max(room, 0) / sum(lengths);
  return { lengths: lengths.map((long) => long * shrink), scrolled: [], window: 0 };
}

/** `least` gives the least height of a widget. */
export function spotsOf(
  rail: RailItem[],
  pages: Page[],
  {
    edge,
    box,
    px,
    least,
  }: { edge: Pinned["edge"]; box: Box; px: number; least: (widget: string) => number | undefined },
): Spot[] {
  const down = isDown({ edge }, box);
  const [length, across] = down ? [box.height, box.width] : [box.width, box.height];
  const [pad, gap] = [Math.min(PAD * px, across * 0.12), GAP * px];
  const wide = across - pad * 2;
  const key = (hasName: boolean | undefined) => {
    const long = wide * (hasName ? (down ? UNDER : BESIDE) : 1);
    return { long, least: Math.min(FINGER, long) };
  };
  const parts = rail.flatMap((item): Part[] => {
    if ("space" in item) return [{ long: 0, least: 0 }];
    if ("pages" in item) {
      const shown = pages.filter((page) => page.rail !== false);
      return shown.map((page) => ({
        spot: { id: `page ${page.id}`, item, page } as Part["spot"],
        ...key(item.labels),
      }));
    }
    const spot = { id: item.id, item } as Part["spot"];
    if ("title" in item) return [{ spot, ...key(item.labels) }];
    const short = wide * SHORTEST;
    return [{ spot, long: Math.max((least(item.widget) ?? 0) * px, short), least: short }];
  });
  const count = parts.filter(({ spot }) => spot).length;
  const room = length - pad * 2 - gap * Math.max(count - 1, 0);
  const { lengths, scrolled, window } = lengthsOf(parts, room, gap);
  const spaces = parts.length - count;
  const spare = spaces > 0 && scrolled.length === 0 ? Math.max(room - sum(lengths), 0) / spaces : 0;
  const along = (at: number, long: number): Box =>
    down
      ? { left: box.left + pad, top: box.top + at, width: wide, height: long }
      : { left: box.left + at, top: box.top + pad, width: long, height: wide };
  // A widget has no plate of its own, so its words may go nearer to the edge than a key: a rail is about as wide as one word.
  const wider = (spot: Part["spot"], one: Box): Box =>
    down && spot && "widget" in spot.item ? { ...one, left: one.left - pad / 2, width: one.width + pad } : one;
  let at = pad;
  let within: Box | undefined;
  return parts.flatMap(({ spot }, i) => {
    if (!spot) {
      at += spare;
      return [];
    }
    const isScrolled = scrolled.includes(i);
    if (isScrolled) within ??= along(at, window);
    const place = { ...spot, box: wider(spot, along(at, lengths[i])), within: isScrolled ? within : undefined } as Spot;
    at += lengths[i] + gap;
    // What follows stands after the window, and not after all that is in it.
    if (within && i === scrolled.at(-1)) at = (down ? within.top - box.top : within.left - box.left) + window + gap;
    return [place];
  });
}
