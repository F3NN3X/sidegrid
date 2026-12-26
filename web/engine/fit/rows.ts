// Which rows of a list can be seen. A list draws them all, up to a limit, and those there is no room for are hidden: how many that is is
// found with the sizes, and after that a row that comes or goes only moves the marks.
import { mark, say } from "../write";

/** What stands in a list: the rows, and the line that says how many more there are. */
export const partsOf = (list: Element) => ({
  body: list.querySelector(":scope > .rows") as HTMLElement,
  more: list.querySelector(":scope > .more") as HTMLElement | null,
});
export const itemsOf = (list: Element) => [...partsOf(list).body.querySelectorAll<HTMLElement>(":scope > .item")];

/** Where an item begins and ends, in px from the edge that the list begins at: the top, or the foot. */
export function spanOf(body: HTMLElement, { offsetTop, offsetHeight }: HTMLElement): { from: number; to: number } {
  if (!body.hasAttribute("data-foot")) return { from: offsetTop, to: offsetTop + offsetHeight };
  const to = body.clientHeight - offsetTop;
  return { from: to - offsetHeight, to };
}

/** How high the line is that says how many more there are, to a part of a px: rounded, a row can stick out by as much. */
export const heightOfMore = (more: Element | null) =>
  more ? Number.parseFloat(getComputedStyle(more).height) || 0 : 0;

/** Whether they all stand beside each other. */
export const isAcross = (list: Element) => partsOf(list).body.matches("[data-across=all]");

/** How many it may show, or all of them. */
export const roomOf = (list: Element) => {
  const room = list.getAttribute("data-room");
  return room === null ? Number.POSITIVE_INFINITY : Number(room);
};

/** The most lines a text in its rows may take, where one row has no room with all of its own. */
export const linesOf = (list: HTMLElement) => Number(list.style.getPropertyValue("--most-lines")) || undefined;
export function showLines(list: HTMLElement, most: number | undefined) {
  if (most === undefined) list.style.removeProperty("--most-lines");
  else list.style.setProperty("--most-lines", String(most));
}

/** Shows so many rows, and never none, from the one it has come to when they take turns. */
export function showRows(list: Element, count: number) {
  const [items, room] = [itemsOf(list), Math.max(count, 1)];
  const isShort = room < items.length;
  mark(list, "data-room", isShort ? String(room) : undefined);
  const turn = isShort && list.getAttribute("data-overflow") === "turn" ? Number(list.getAttribute("data-turn")) : 0;
  const from = isShort ? (turn % Math.ceil(items.length / room)) * room : 0;
  items.forEach((item, i) => {
    mark(item, "data-beyond", i >= from && i < from + room ? undefined : "");
  });
  const { more } = partsOf(list);
  // There can be more of them than are drawn.
  const all = Number(list.getAttribute("data-rows"));
  const left = isShort || all > items.length ? all - Math.min(room, items.length) : 0;
  if (!more) return;
  mark(more, "data-shown", left > 0 ? "" : undefined);
  say(more, `+${left} more`);
}

/** Leaves no room for the columns of a table that were dropped. */
export function showColumns(list: Element) {
  const { body } = partsOf(list);
  [...(body.querySelector(":scope > .line")?.children ?? [])].forEach((cell, i) => {
    if (cell.hasAttribute("data-dropped")) body.style.setProperty(`--column-${i}`, "0px");
    else body.style.removeProperty(`--column-${i}`);
  });
}

/** The next ones of a list whose rows take turns. */
export function turnRows(list: Element) {
  const room = roomOf(list);
  if (room === Number.POSITIVE_INFINITY) return;
  list.setAttribute("data-turn", String(Number(list.getAttribute("data-turn")) + 1));
  showRows(list, room);
}

/** The least an item on one line with the others has, in px. */
const NARROW = 24;
/** How many there is room for beside each other, on one line. The first is always there: whether it has room is seen on itself. */
function countAcross(body: HTMLElement, all: number): number {
  const { columnGap } = getComputedStyle(body);
  const [gap, wide] = [Number.parseFloat(columnGap) || 0, Number.parseFloat(body.style.getPropertyValue("--wide"))];
  return Math.min(Math.max(Math.floor((body.clientWidth + gap) / ((wide || NARROW) + gap)), 1), all);
}

/** By this many px a row may stick out: sizes are told in whole px. With more, a g loses its tail. */
const BELOW = 1;

/** How far the rows that are shown reach. */
function reachOf(list: Element) {
  const { body } = partsOf(list);
  return Math.max(0, ...itemsOf(list).map((item) => (item.offsetHeight > 0 ? spanOf(body, item).to : 0)));
}

/**
 * Whether the rows have to be counted again: those that are shown are higher than there is room, or lower than they were while others
 * or lines wait. `had` is how far they reached before. Read when the page is laid out anyway.
 */
export function isMiscounted(list: HTMLElement, had: number): { reach: number; isOff: boolean } {
  const reach = reachOf(list);
  const { clientHeight } = partsOf(list).body;
  const isWaiting = roomOf(list) !== Number.POSITIVE_INFINITY || linesOf(list) !== undefined;
  return { reach, isOff: reach > clientHeight + BELOW || (isWaiting && reach < had - 1) };
}

/** How many rows have room when they take turns: as many as in every turn. None when one of them has no room by itself. */
function countTurns(body: HTMLElement, items: HTMLElement[], room: number): number {
  for (let count = items.length; count > 0; count--) {
    const isRoomy = items.every((item, i) => {
      const first = items[i - (i % count)];
      return spanOf(body, item).to - spanOf(body, first).from <= room + BELOW;
    });
    if (isRoomy) return count;
  }
  return 0;
}

const isTurning = (list: Element) => list.getAttribute("data-overflow") === "turn";
/** The height there is for rows that take turns: the head of a table is there in every turn. */
const roomForTurns = (body: HTMLElement, items: HTMLElement[]) =>
  body.clientHeight - (items[0] ? spanOf(body, items[0]).from : 0);

/** How many rows there is room for, with the line for the others when not all of them have. */
export function countRows(list: Element): number {
  const items = itemsOf(list);
  if (list.getAttribute("data-overflow") === "scroll") return items.length;
  const { body, more } = partsOf(list);
  if (isAcross(list)) return countAcross(body, items.length);
  if (isTurning(list)) return countTurns(body, items, roomForTurns(body, items));
  const ends = items.map((item) => spanOf(body, item).to);
  const within = (room: number) => {
    const first = ends.findIndex((end) => end > room + BELOW);
    return first < 0 ? items.length : first;
  };
  const all = within(body.clientHeight);
  return all === items.length ? all : within(body.clientHeight - heightOfMore(more));
}

/**
 * After how many lines the texts have to end for a row that has no room by itself. It may not be enough yet, and it is never fewer than
 * have to be. Undefined: they have one line each already.
 */
export function fewerLines(list: Element): number | undefined {
  const items = itemsOf(list);
  if (items.length === 0) return undefined;
  const { body, more } = partsOf(list);
  const top = items[0].offsetTop;
  const turns = isTurning(list);
  const room = roomForTurns(body, items) - (turns || items.length === 1 ? 0 : heightOfMore(more));
  // Without turns only the first ones are seen: more than one when they stand beside each other.
  const all = (turns ? items : items.filter(({ offsetTop }) => offsetTop === top)).flatMap((item) => {
    const texts = [...item.querySelectorAll<HTMLElement>(".text[data-lines]")];
    const over = item.offsetHeight - room - BELOW;
    if (over <= 0 || texts.length === 0) return [];
    const heights = texts.map((text) => Number.parseFloat(getComputedStyle(text).lineHeight));
    const lines = Math.max(...texts.map(({ clientHeight }, i) => Math.round(clientHeight / heights[i])));
    const less = Math.ceil(over / (Math.max(...heights) * texts.length));
    return lines > 1 ? [Math.max(lines - less, 1)] : [];
  });
  return all.length > 0 ? Math.min(...all) : undefined;
}
