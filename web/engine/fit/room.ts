// What has no room on a card, and which of the parts that may go would make some. It is told from one look at the page: to try each of them
// would have the page laid out every time. What it says is looked at once more, so it only has to be nearly right.

export type Side = "Width" | "Height";

/** Something that sticks out, and by how many px. */
export interface Lack {
  node: Element;
  side: Side;
  by: number;
  /** The same without some of what may go, when more is known of it than what is seen. */
  without?: (gone: Element[]) => number;
}

/** A part that may go, by its number. */
export type Drop = [order: number, node: Element];

/** Whether its parts stand one after the other on this side. If not, the largest of them says how large it is. */
const isAlong = (box: Element, side: Side) =>
  box.matches(".row, .line, .heading, .stat:not([data-over]), .rows[data-across]") === (side === "Width");

/** How large it is, with all that sticks out of it. */
const sizeOf = (node: Element, side: Side) => Math.max((node as HTMLElement)[`offset${side}`], node[`scroll${side}`]);

const gapOf = (box: Element | null, side: Side) =>
  box ? Number.parseFloat(getComputedStyle(box)[side === "Width" ? "columnGap" : "rowGap"]) || 0 : 0;

/** How much smaller it would be without these, which are in it or are it. */
function freed(node: Element, side: Side, gone: Element[]): number {
  if (gone.includes(node)) return sizeOf(node, side) + gapOf(node.parentElement, side);
  const inside = gone.filter((one) => node.contains(one));
  if (inside.length === 0) return 0;
  const parts = [...node.children].map((part) => ({ size: sizeOf(part, side), less: freed(part, side, inside) }));
  if (isAlong(node, side)) return parts.reduce((sum, { less }) => sum + less, 0);
  const largest = (sizes: number[]) => Math.max(...sizes, 0);
  return largest(parts.map(({ size }) => size)) - largest(parts.map(({ size, less }) => size - less));
}

/** Whether it would have room without these: they are smaller in it, or beside it or what it is in. */
export function hasRoom({ node, side, by, without }: Lack, gone: Element[]): boolean {
  if (without) return without(gone) <= 1;
  if (gone.some((one) => one.contains(node))) return true;
  let room = freed(node, side, gone);
  for (let at = node; room < by - 1 && at.parentElement && !at.matches(".body"); at = at.parentElement) {
    const { parentElement: box } = at;
    if (!isAlong(box, side)) continue;
    for (const beside of box.children) if (beside !== at) room += freed(beside, side, gone);
  }
  return room >= by - 1;
}

/** The least a part needs that has no parts of its own that may go. A text can be cut, so in width it needs nothing. */
function leastOfOne(node: HTMLElement, side: Side): number {
  // Behind a number stands the widest it can become.
  if (node.matches(".number"))
    return Math.max(...([...node.children] as HTMLElement[]).map((value) => value[`offset${side}`]));
  const isText = node.matches(".text, .heading");
  if (isText || node.matches("[data-part=icon], .symbol")) return isText && side === "Width" ? 0 : sizeOf(node, side);
  const { flexGrow, minWidth, minHeight } = getComputedStyle(node);
  if (side === "Width") return Number.parseFloat(minWidth) || 0;
  // What grows into the room there is needs no more than its sheet gives it, and neither does a picture as high as what is beside it.
  return Number(flexGrow) > 0 || node.matches(".row > .picture:not([data-size])")
    ? Number.parseFloat(minHeight) || 0
    : sizeOf(node, side);
}

/** A list of which as many stand side by side as there is room for, and share the height. */
export const BESIDE = ".rows[data-fill][data-across=auto]";
/**
 * How much lower a list would be without these. Of one whose lines share the height, as much as each on a line. Of another, what they take
 * in the rows it has to show, and of those on one line the least.
 */
function freedIn(node: Element, gone: Element[], list: Least): number {
  const items = [...node.querySelectorAll<HTMLElement>(":scope > .rows > .item")];
  const least = (some: HTMLElement[]) =>
    Math.min(...some.map((item) => leastSize(item, "Height", [], list) - leastSize(item, "Height", gone, list)));
  if (items.length === 0) return 0;
  if (node.querySelector(`:scope > ${BESIDE}`)) return least(items);
  const shown = items.slice(0, list.rows);
  const lines = new Set(shown.map((item) => item.offsetTop));
  return [...lines].reduce((sum, top) => sum + least(shown.filter((item) => item.offsetTop === top)), 0);
}

/** The least height of a list, and how many rows that is. */
interface Least {
  rows: number;
  of: (list: HTMLElement) => number;
}

/** How large it has to be at least without these. */
function leastSize(node: HTMLElement, side: Side, gone: Element[], list: Least): number {
  if (gone.includes(node) || node.getClientRects().length === 0) return 0;
  if (node.matches(".list")) return side === "Height" ? list.of(node) - freedIn(node, gone, list) : 0;
  if (!node.matches(".body, .row, .col, .stat, .item, .cell")) return leastOfOne(node, side);
  const parts = ([...node.children] as HTMLElement[]).map((part) => leastSize(part, side, gone, list));
  const style = getComputedStyle(node);
  const [start, end] =
    side === "Width" ? [style.paddingLeft, style.paddingRight] : [style.paddingTop, style.paddingBottom];
  const pads = Number.parseFloat(start) + Number.parseFloat(end);
  if (!isAlong(node, side)) return Math.max(0, ...parts) + pads;
  const gaps = Math.max(parts.filter((size) => size > 0).length - 1, 0) * gapOf(node, side);
  return parts.reduce((sum, size) => sum + size, 0) + gaps + pads;
}

/**
 * The same, but what sticks out on a side told once, for all of the card: a box that has no room is often pressed by the others, and what
 * they would give it they may need themselves. When there would be room for each, it stays as it is seen.
 */
export function inAll(lacks: Lack[], body: HTMLElement, list: Least): Lack[] {
  return (["Width", "Height"] as const).flatMap((side) => {
    const seen = lacks.filter((lack) => lack.side === side);
    const without = (gone: Element[]) => leastSize(body, side, gone, list) - body[`client${side}`];
    const by = seen.length > 0 ? without([]) : 0;
    return by > 1 ? [{ node: body, side, by, without }] : seen;
  });
}

/** The parts with one of these numbers. */
export const nodesOf = (orders: number[], drops: Drop[]) =>
  drops.filter(([order]) => orders.includes(order)).map(([, node]) => node);

/** The numbers of what has to go for these to have room: the highest go first, and none that helps nothing. Undefined: all isn't enough. */
export function shed(lacks: Lack[], drops: Drop[]): number[] | undefined {
  const isEnough = (orders: number[]) => {
    const gone = nodesOf(orders, drops);
    return lacks.every((lack) => hasRoom(lack, gone));
  };
  const orders = [...new Set(drops.map(([order]) => order))].sort((a, b) => b - a);
  const count = orders.findIndex((_, i) => isEnough(orders.slice(0, i + 1)));
  if (count < 0) return undefined;
  let gone = orders.slice(0, count + 1);
  // What turns out to help nothing comes back, the most important first.
  for (const order of gone.toReversed()) {
    const others = gone.filter((one) => one !== order);
    if (isEnough(others)) gone = others;
  }
  return gone;
}
