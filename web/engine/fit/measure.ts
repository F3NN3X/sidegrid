// What a card is made of for its size, and what the page says of it. Everything here only reads.
import { BESIDE, type Drop, type Lack } from "./room";
import { heightOfMore, isAcross, itemsOf, partsOf, spanOf } from "./rows";

/** What a drawing, a graph and a bar beside a text keep of the size they have beside text of the normal size. */
const [DRAWING, GRAPH, BAR] = [0.85, 0.7, 0.5];
/** Bars that get the width a text leaves them. */
const BESIDE_TEXT = ":is(.row, .cell) > :is(.bar:not([data-upright]), .range)";
/** A list with less to see than this has no room. */
const LEAST_ROWS = 2;
export const HEADING = "heading";

const GIVEN = ":is(.span, .place)";

/**
 * The number of a title that somebody gave a widget without a line for one. It goes last, and never to make room for a part: only where
 * nothing of the widget would be left beside it. No widget has a number below 1.
 */
export const TITLE = 0;

export interface Parts {
  /** The numbers of what has gone from the start. */
  gone?: number[];
  body: HTMLElement;
  /** What has to have room for all that is in it. */
  boxes: Element[];
  /** By what they have in common. Those that belong together have the same size, whichever of them is the long one. */
  texts: Map<string, HTMLElement[]>;
  /** What has an edge of its own in the card, and room between that and what is in it. */
  tiles: HTMLElement[];
  /** What stands under a text and isn't meant to be larger than that, by what they have in common. */
  under: [over: string, below: string][];
  headings: HTMLElement[];
  drops: Drop[];
  /** What stands round those that may go, the innermost first. With nothing left in it, it takes no room either. */
  holders: HTMLElement[];
  drawings: HTMLElement[];
  lists: HTMLElement[];
  /** How many rows a list has to have room for to be worth it. */
  leastRows: number;
  /** Whether there is a message in one of the rows. */
  hasMessages: boolean;
}

/**
 * A text in a row that comes from a value and may take several lines. What it says decides no size, so it isn't among the texts: it is
 * drawn at the size of its list, and ends where it has no more lines. In a field that is to be full it is a name like any other.
 */
const MESSAGE = ".rows:not([data-fill]) > .item .text[data-live][data-lines]";

/** What a note at the top says from a value. It has a room of its own, so what it says decides no size either: see heading.tsx. */
const NOTE = ".heading > [data-part=note][data-live]";

const groupOf = (text: Element, lists: Element[]) => {
  const list = text.closest(".list");
  const place = text.closest(".heading") ? HEADING : list ? lists.indexOf(list) : "";
  return [text.getAttribute("data-part"), text.getAttribute("data-size"), place].join(" ");
};

const SIZES = ["XS", "S", "M", "L", "XL", "XXL"];
/** The texts of a column that aren't smaller than the ones that follow them there. */
function underIn(columns: Element[], lists: Element[]): Parts["under"] {
  const size = (text: Element) => SIZES.indexOf(text.getAttribute("data-size") ?? "S");
  return columns.flatMap((column) => {
    const texts = [...column.children].filter((one) => one.matches(".text"));
    return texts.flatMap((over, i) =>
      texts
        .slice(i + 1)
        .filter((below) => size(below) <= size(over))
        .map((below): [string, string] => [groupOf(over, lists), groupOf(below, lists)]),
    );
  });
}

export function partsIn(body: HTMLElement): Parts {
  const all = <N extends Element = HTMLElement>(selector: string) => [...body.querySelectorAll<N>(selector)];
  const lists = all(".list");
  const texts = new Map<string, HTMLElement[]>();
  // What stands in a block of a timeline has the room its time gives it, and in a place of a drawing what that gives: they decide no size.
  for (const text of all(`.text:not(.more, ${GIVEN} .text, ${MESSAGE}, ${NOTE})`)) {
    const group = groupOf(text, lists);
    texts.set(group, [...(texts.get(group) ?? []), text]);
  }
  return {
    body,
    boxes: [
      body,
      ...all(".row, .col, .number:not([data-slotted]), .stat, .rows, .list[data-none], .idle, .said").filter(
        (box) => !box.closest(GIVEN),
      ),
    ],
    texts,
    tiles: all(":is(.row, .col)[data-part=tile]"),
    under: underIn(all(".col"), lists),
    headings: all(".heading"),
    drops: all("[data-drop]").map((node) => [Number(node.getAttribute("data-drop")), node]),
    holders: all(":is(.row, .col):not([data-part])")
      .filter((box) => box.matches("[data-bare]") || box.querySelector("[data-drop]"))
      .reverse(),
    drawings: all(
      `.gauge, .rings, .clock, .compass, .sunpath, .timeline, .trend, .heat, .meter, .spectrum, .fader, .draw, .web, .video, .bar[data-upright], ${BESIDE_TEXT}`,
    ),
    lists,
    // What stands side by side and shares the height is a drawing each: one that can be seen says more than two that can't.
    leastRows: body.querySelector(`.rows:not(${BESIDE})`) ? LEAST_ROWS : 1,
    hasMessages: body.querySelector(MESSAGE) !== null,
  };
}

const inside = document.createRange();
/** How many px of a text can't be seen. A part of a px is enough for the browser to put dots in the place of its last letters. */
export function cutOff(text: HTMLElement): number {
  if (text.matches("[data-lines]")) {
    const { clientWidth, clientHeight, scrollWidth, scrollHeight } = text;
    // A word that is wider than a line gets dots too, however many lines there are.
    const wide = scrollWidth - clientWidth;
    return Math.max(wide, scrollHeight > clientHeight + 2 ? clientWidth * (scrollHeight / clientHeight - 1) : 0);
  }
  inside.selectNodeContents(text);
  const { right, width } = text.getBoundingClientRect();
  // What isn't drawn isn't cut.
  if (width === 0 && text.getClientRects().length === 0) return 0;
  // The dots come before the room that a chip has beside its letters.
  const pad = text.matches("[data-part=chip]") ? Number.parseFloat(getComputedStyle(text).paddingRight) : 0;
  // The page can be drawn smaller than it is. The other width is in whole px, so less than one between them is nothing.
  const zoom = Math.abs(text.offsetWidth - width) < 1 ? 1 : text.offsetWidth / width;
  const off = (inside.getBoundingClientRect().right - right) * zoom + pad;
  return off > 0.02 ? off : 0;
}
const isCut = (text: HTMLElement) => cutOff(text) > 0;

/** The texts of these groups that aren't whole, and by how much. A part of a px is as bad as one. */
export const cutsIn = ({ texts }: Parts, groups: string[]): Lack[] =>
  groups
    .flatMap((group) => texts.get(group) ?? [])
    .map((node): Lack => ({ node, side: "Width", by: cutOff(node) }))
    .filter(({ by }) => by > 0)
    .map((lack) => ({ ...lack, by: lack.by + 1 }));

/** The names of the texts that aren't whole. */
export function cutIn({ texts }: Parts): Set<string> {
  const cut = new Set<string>();
  for (const [group, all] of texts) if (all.some(isCut)) cut.add(group);
  return cut;
}

/** The least a text is drawn in, in px, as the sheets have it. */
const LEAST_TEXT = 11;
/** Whether some of these can be written smaller. */
export const canShrink = ({ texts }: Parts, group: string) =>
  (texts.get(group) ?? []).some((text) => Number.parseFloat(getComputedStyle(text).fontSize) > LEAST_TEXT);

/** How much of the text of these that is cut the most can be seen: that much smaller it is whole, or nearly. */
export const shareSeen = ({ texts }: Parts, group: string) =>
  Math.min(1, ...(texts.get(group) ?? []).map((text) => text.clientWidth / (text.clientWidth + cutOff(text) + 1) || 1));

/** What says what a number is. Without it the number is of nothing, so it is the last that is cut. */
export const isLabel = (group: string) => /^(label|title) /.test(group);
/** How many of them aren't whole that the widget itself wrote. A name that comes from a value is as long as it is. */
export const labelsCut = ({ texts }: Parts) =>
  [...texts].flatMap(([group, all]) =>
    isLabel(group) ? all.filter((text) => !text.matches("[data-live]") && isCut(text)) : [],
  ).length;

/** What keeps its size together with these: a title line, everything in the rows of a list, and else what they have in common. */
export const holderOf = (group: string) => {
  const [, , place] = group.split(" ");
  if (place === HEADING) return HEADING;
  return /^\d+$/.test(place) ? `list ${place}` : group;
};

/** The labels of which some take two lines: the others take the room of two, so that what is below them is on one line. */
export const tallIn = ({ texts }: Parts) =>
  [...texts].flatMap(([group, all]) => {
    if (!isLabel(group) || all.length < 2 || !all[0].matches("[data-lines]")) return [];
    const heights = all.map((text) => text.clientHeight).filter((height) => height > 0);
    return Math.max(...heights) > Math.min(...heights) * 1.5 ? [group] : [];
  });

/** What sticks out of its box. How many rows a list shows isn't settled yet when `isOpen`. */
export const lacksIn = ({ boxes }: Parts, isOpen: boolean): Lack[] =>
  boxes.flatMap((box) => {
    // Rows are told to the px: they are counted again at the size that is found, and none may go then.
    const isRows = box.matches(".rows");
    const lacks: Lack[] = [
      { node: box, side: "Width", by: box.scrollWidth - box.clientWidth },
      { node: box, side: "Height", by: box.scrollHeight - box.clientHeight + (isRows ? 1 : -1) },
    ];
    // Rows that go out below are counted, or can be scrolled to. Aligned ones are as high as what is in them, so that has to give first.
    const isAlong =
      isRows &&
      ((isOpen && !box.matches("[data-across=all], [data-aligned]")) ||
        box.parentElement?.getAttribute("data-overflow") === "scroll");
    return lacks.filter(({ side, by }) => by > 1 && !(isAlong && side === "Height"));
  });

/** A small tile has less room to give away: no more than this part of its side stays free at each edge, as on a small card (theme/look.ts). */
const LEAST_PAD = 0.12;
const WRITTEN = ".text, .number";
/**
 * By how many px what is in each tile comes too near to its edge, on the side where that is the most. What a box has in its own padding
 * doesn't stick out of it, so `lacksIn` only sees what comes after that.
 */
export const intoPads = ({ tiles }: Parts) =>
  tiles.map((tile) => {
    const box = tile.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) return 0;
    const { paddingTop, paddingRight, paddingBottom, paddingLeft } = getComputedStyle(tile);
    // The page can be drawn smaller than it is.
    const zoom = tile.offsetWidth / box.width;
    const near = (pad: string, side: number, free: number) =>
      Math.min(Number.parseFloat(pad), side * zoom * LEAST_PAD) - free * zoom;
    return Math.max(
      0,
      ...[...tile.children].flatMap((one) => {
        // A graph or an icon may reach there: only what is read has to keep off.
        if (!one.matches(WRITTEN) && !one.querySelector(WRITTEN)) return [];
        const { top, right, bottom, left, width, height } = one.getBoundingClientRect();
        if (width === 0 || height === 0) return [];
        return [
          near(paddingTop, box.height, top - box.top),
          near(paddingRight, box.width, box.right - right),
          near(paddingBottom, box.height, box.bottom - bottom),
          near(paddingLeft, box.width, left - box.left),
        ];
      }),
    );
  });

/** Whether what is in the tiles keeps off their edges, or comes no nearer than it did before. Up to a px is only how lines are rounded. */
export const keepsPads = (parts: Parts, had: number[] = []) =>
  intoPads(parts).every((by, i) => by <= (had[i] ?? 0) + 1);

/** The lists that show fewer rows than are worth a list. One that leaves out what has no room is worth it with one. */
export const shortIn = ({ lists, leastRows }: Parts, rows: number[]): Lack[] =>
  lists.flatMap((list, i) => {
    const least = isLoose(list) ? 1 : leastRows;
    if (list.offsetParent === null || rows[i] >= Math.min(itemsOf(list).length, least)) return [];
    return [{ node: list, side: "Height", by: Math.max(leastOfList(leastRows)(list) - list.clientHeight, 2) }];
  });

/** The height a list has to have to show so many rows, all its rows drawn. */
export const leastOfList = (rows: number) => (list: HTMLElement) => {
  const [items, { body, more }] = [itemsOf(list), partsOf(list)];
  if (items.length === 0) return list.offsetHeight;
  if (isAcross(list)) return body.scrollHeight;
  if (rows === 0) return spanOf(body, items[0]).from;
  return spanOf(body, items[Math.min(items.length, rows) - 1]).to + (items.length > rows ? heightOfMore(more) : 0);
};

/** Whether what has no room on its one line is left out. A field that is to be full isn't one. */
export const isLoose = (list: Element) =>
  isAcross(list) && list.matches('[data-overflow="cut"]') && !partsOf(list).body.matches("[data-fill]");

/** Before any of them gives: all of what is left out where there is no room. How many others show is counted. */
export const allAcross = ({ lists }: Parts) =>
  lists.map((list) => (isLoose(list) ? itemsOf(list).length : Number.POSITIVE_INFINITY));

/** How wide a list can be. In a column that puts it at one side it is only as wide as what is in it. */
function roomFor(list: Element): number {
  const column = list.parentElement;
  if (!column?.matches(".col")) return list.clientWidth;
  const { paddingLeft, paddingRight } = getComputedStyle(column);
  return column.clientWidth - Number.parseFloat(paddingLeft) - Number.parseFloat(paddingRight);
}

/** What is shown on one line: how many there are, how many of them have room, and how wide one is with the space after it. */
function lineOf(list: Element) {
  const { body } = partsOf(list);
  const items = itemsOf(list).filter((item) => item.offsetWidth > 0);
  const gap = Number.parseFloat(getComputedStyle(body).columnGap) || 0;
  const room = roomFor(list);
  let step = (Number.parseFloat(body.style.getPropertyValue("--wide")) || 0) + gap;
  let fits = 0;
  // They are all as wide as the widest of them.
  for (const item of items) {
    // To a part of a px: rounded up, the widths of many would be more than there is.
    const needs = Number.parseFloat(getComputedStyle(item).width) + item.scrollWidth - item.clientWidth;
    const cut = isLoose(list) ? Math.max(0, ...[...item.querySelectorAll<HTMLElement>(".text")].map(cutOff)) : 0;
    // A part of a px is as bad as one.
    const whole = cut > 0 ? needs + cut + 1 : needs;
    // One that isn't whole when it is alone either is cut.
    const next = Math.max(step, (whole <= room ? whole : needs) + gap);
    if (fits > 0 && (fits + 1) * next - gap > room + 1) break;
    step = next;
    fits++;
  }
  return { shown: items.length, fits, step };
}

/**
 * How many of each list to show when what stands on one line needs more room than there is. Where the lists take room from each other, the
 * longest gives first, the last one of several. `isStuck`: nothing else helps, so any list gives. Else only those that leave out what has
 * no room, and that also for a text that is cut. Undefined: none can give anything. It is told from one look, so it only has to be nearly
 * right.
 */
export function fewerAcross(parts: Parts, isStuck: boolean): number[] | undefined {
  const { lists } = parts;
  const lines = lists.map((list) => ((isStuck ? isAcross(list) : isLoose(list)) ? lineOf(list) : undefined));
  const most = lines.map((line) => line?.fits ?? 0);
  for (const { node, side, by } of lacksIn(parts, true)) {
    if (side !== "Width") continue;
    const near = lines.flatMap((line, i) =>
      line && (node.contains(lists[i]) || lists[i].contains(node)) ? [{ ...line, i }] : [],
    );
    let left = by - near.reduce((sum, { i, shown, step }) => sum + (shown - most[i]) * step, 0);
    while (left > 1) {
      const longest = near.reduce((a, b) => (most[b.i] >= most[a.i] ? b : a), near[0]);
      if (!longest || most[longest.i] <= 1) break;
      most[longest.i]--;
      left -= longest.step;
    }
  }
  const gives = lines.map((line, i) => line !== undefined && most[i] < line.shown);
  return gives.includes(true) ? most.map((count, i) => (gives[i] ? count : Number.POSITIVE_INFINITY)) : undefined;
}

/** How many places of a field that is to be full aren't there, or aren't whole, such as the last weeks of a month. */
export const placesLost = ({ lists }: Parts, rows: number[]) =>
  lists.reduce((lost, list, i) => {
    // With as many beside each other as there is room for, none has a place of its own.
    if (!list.querySelector(":scope > [data-fill]:not([data-across=auto])")) return lost;
    const items = itemsOf(list);
    return (
      lost +
      items.length -
      rows[i] +
      items.filter((item) => [...item.querySelectorAll<HTMLElement>(".text")].some(isCut)).length
    );
  }, 0);

/** Whether something of the widget can be seen beside its title line and the word for how many more there are. */
export function hasContent({ body }: Parts): boolean {
  const { bottom } = body.getBoundingClientRect();
  return [...body.querySelectorAll(":not(.heading, .heading *, .more, .more *, svg *)")].some((node) => {
    if (node.childElementCount > 0 && !node.matches("svg")) return false;
    const box = node.getBoundingClientRect();
    // The line of a text is higher than its letters, so it can reach a little below.
    const isOn = bottom - box.top > box.height / 2;
    return box.width > 2 && box.height > 2 && isOn && node.checkVisibility();
  });
}

/** Of a text that is cut, less than this part says nothing any more. */
const LEAST_SEEN = 1 / 3;
/** Whether there is a text of which nearly nothing can be seen. */
export const isUseless = ({ texts }: Parts) =>
  [...texts.values()].flat().some((text) => {
    const [off, { clientWidth }] = [cutOff(text), text];
    return off > 0 && clientWidth / (clientWidth + off) < LEAST_SEEN;
  });

/** The least each drawing keeps of its size, however large the text beside it can become. */
export const leastOf = ({ drawings }: Parts) =>
  drawings.map((node): [width: number, height: number] => {
    const isGraph = node.matches(".trend, .heat, .timeline, .draw, .web, .video");
    const least = isGraph ? GRAPH : node.matches(BESIDE_TEXT) ? BAR : DRAWING;
    return [node.offsetWidth * least, node.offsetHeight * least];
  });

export const holdsSize = ({ drawings }: Parts, least: [number, number][]) =>
  drawings.every((node, i) => {
    // Those in rows that aren't shown at this size have none.
    if (node.getClientRects().length === 0) return true;
    return node.offsetWidth >= least[i][0] && node.offsetHeight >= least[i][1];
  });
