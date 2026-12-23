// The parts of a page that a theme says something of, and which of them is under the pointer.
import type { Part } from "../../formats/types.ts";

interface Kind {
  title: string;
  /** What can be changed of it. */
  has: readonly ("box" | "text")[];
}

const BOX = ["box"] as const;
const TEXT = ["text"] as const;
const BOTH = ["box", "text"] as const;

/** Those that are drawn as somebody may want them otherwise. What isn't here is drawn by the theme alone. */
export const PARTS: Partial<Record<Part, Kind>> = {
  card: { title: "Card", has: BOX },
  heading: { title: "Head of a card", has: BOX },
  title: { title: "Title", has: TEXT },
  number: { title: "Number", has: TEXT },
  unit: { title: "Unit", has: TEXT },
  decimals: { title: "Decimals", has: TEXT },
  label: { title: "Small text", has: TEXT },
  text: { title: "Text", has: TEXT },
  icon: { title: "Icon", has: TEXT },
  row: { title: "Row of a list", has: BOTH },
  "row-head": { title: "Start of a row", has: TEXT },
  cell: { title: "Cell of a table", has: TEXT },
  chip: { title: "Chip", has: BOTH },
  button: { title: "Key", has: BOTH },
  toggle: { title: "Switch", has: BOX },
  fader: { title: "Slider", has: BOX },
  tab: { title: "Item in the rail", has: BOTH },
  tile: { title: "Tile", has: BOTH },
  block: { title: "Block of a timeline", has: BOTH },
  bar: { title: "Bar", has: BOX },
  "bar-fill": { title: "Filled part of a bar", has: BOX },
  divider: { title: "Line between", has: BOX },
  cover: { title: "Cover", has: BOX },
  digit: { title: "Digit", has: BOTH },
  lamp: { title: "Lamp", has: BOX },
  alert: { title: "Alert", has: BOTH },
  island: { title: "Island", has: BOTH },
};

export type PartName = keyof typeof PARTS;
export const isPart = (name: string | null | undefined): name is PartName => !!name && Object.hasOwn(PARTS, name);

const nameOf = (node: Element) => node.getAttribute("data-part");
const isSeen = (node: Element) => node.checkVisibility({ opacityProperty: true, visibilityProperty: true });
const partsIn = (root: ShadowRoot) => [...root.querySelectorAll("[data-part]")].filter((node) => isPart(nameOf(node)));

/**
 * The smallest part at this place of the window. The page can't be touched, so the browser says nothing of what is there.
 */
export function partAt(root: ShadowRoot, x: number, y: number): Element | undefined {
  let found: { node: Element; size: number } | undefined;
  for (const node of partsIn(root)) {
    const { left, top, width, height } = node.getBoundingClientRect();
    if (x < left || y < top || x > left + width || y > top + height) continue;
    const size = width * height;
    // Of two of the same size it is the one inside the other.
    if ((!found || size <= found.size) && isSeen(node)) found = { node, size };
  }
  return found?.node;
}

/** The first of these that is seen, on the same card when there is one. */
export function firstOf(root: ShadowRoot, part: PartName, card?: string): Element | undefined {
  const all = partsIn(root).filter((node) => nameOf(node) === part && isSeen(node));
  return all.find((node) => card !== undefined && cardOf(node) === card) ?? all[0];
}

export const partOf = (node: Element) => nameOf(node) as PartName;
export const cardOf = (node: Element) => node.closest("[data-card]")?.getAttribute("data-card") ?? undefined;
