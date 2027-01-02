// The size of one card. First texts that aren't whole become a step smaller, and what may go goes, the highest number first, and only what
// makes room. Then the rest is made as large as it can be: numbers follow the size, labels and headings less, and one that has no room
// stays as it was while the others grow. Every size that is tried has the page laid out, so few are.
import { mark } from "../write";
import {
  allAcross,
  canShrink,
  cutIn,
  cutOff,
  cutsIn,
  fewerAcross,
  HEADING,
  hasContent,
  holderOf,
  holdsSize,
  intoPads,
  isLabel,
  isLoose,
  isUseless,
  keepsPads,
  labelsCut,
  lacksIn,
  leastOf,
  leastOfList,
  type Parts,
  partsIn,
  placesLost,
  shareSeen,
  shortIn,
  TITLE,
  tallIn,
} from "./measure";
import { hasRoom, inAll, nodesOf, shed } from "./room";
import { countRows, fewerLines, isAcross, itemsOf, linesOf, roomOf, showColumns, showLines, showRows } from "./rows";

/** With less than this part of what was cut before, more may go: little is missing. */
const NEARLY = 0.5;
/** The sizes there are, against the normal one. */
const [SMALLEST, LARGEST] = [0.3, 3.2];
/** Down to here text gives the most. Below it, numbers give as much as they have to. */
const TIGHT = 0.6;
/** It is looked for until it is known to a twelfth: less than that nobody sees. */
const CLOSE = 1.08;
/** What is tried where it has no room for what somebody wants. The same for all, so that who wants more never gets less. */
const LESS = [1.75, 1.5, 1.25, 1.1, 1.05];
/** Text larger than this is a poster, unless somebody wants it larger. */
const TEXT = 2;

/** How a card is drawn. It is found once, and then only written. */
export interface Answer {
  size: number;
  /** The numbers of what has gone. */
  gone: number[];
  /** How much larger than usual somebody wants it. */
  by?: number;
  /** How many rows each list shows. */
  rows: number[];
  /** The most each list may show, where what stands on one line needs more room than it says. */
  most?: number[];
  /** The most lines a text in each list may take, where not even one row has room with all of its own. */
  lines: (number | undefined)[];
  /** The texts that are a step smaller, by what they have in common. */
  small: string[];
  /** Labels that all take the room of two lines. */
  tall: string[];
  /** What stays at this size when the rest grows, by its holder (see measure.ts). */
  held: [holder: string, size: number][];
  /** Its labels were made smaller already so that they are whole. */
  isTight?: boolean;
  /** There is no size at which it all has room. */
  isTooSmall?: boolean;
  /** It is still looked for. Until it is found, a message takes one line, however long it is. */
  isSought?: boolean;
}

/** What each card says when its size is found, and when it has none, for whoever shows the stage, such as an editor. */
export const FITTED = "sidegrid-fitted";
/** What is told of a card when its size is found. `isUntitled`: the title that somebody gave it has no room. */
export interface Fitted {
  isTooSmall: boolean;
  isUntitled: boolean;
}

/** Numbers follow the size, text about half of it and headings less. When it's tight, text gives first: the sheets have its least. */
function scales(size: number, by = 1): { number: number; text: number; heading: number } {
  const up = size - 1;
  if (up > 0)
    return { number: size, text: Math.min(1 + up * 0.6, TEXT * by), heading: Math.min(1 + up * 0.45, 1.6 * by) };
  const least = 1 - (1 - TIGHT) * 0.6;
  return { number: size > TIGHT ? 1 + up * 0.6 : (least * size) / TIGHT, text: size, heading: size };
}
const textIn = (group: string, size: number, by?: number) =>
  scales(size, by)[group.endsWith(HEADING) ? "heading" : "text"];
/** These texts at one size, and the labels of them at another. */
const heldAt = (groups: string[], size: number, label = size): Answer["held"] =>
  groups.map((group) => [holderOf(group), textIn(group, isLabel(group) ? label : size)]);

/** What stays at its size, and with it what stands under it: a title is never smaller than the line below it. */
function staysOf(held: Answer["held"], under: Parts["under"]): Map<string, number> {
  const stays = new Map(held);
  for (const [over, below] of under) {
    const [size, holder] = [stays.get(holderOf(over)), holderOf(below)];
    if (size !== undefined) stays.set(holder, Math.min(size, stays.get(holder) ?? size));
  }
  return stays;
}

/** Draws a card as the answer says. It writes and never reads, so a remembered answer costs the page one layout. */
export function put(parts: Parts, answer: Answer) {
  const { size, by, gone, rows, lines, small, tall, held, isTooSmall, isSought } = answer;
  const { body, texts, under, headings, drops, holders, lists } = parts;
  for (const [name, scale] of Object.entries(scales(size, by))) body.style.setProperty(`--${name}`, scale.toFixed(3));
  for (const [order, node] of drops) mark(node, "data-dropped", gone.includes(order) ? "" : undefined);
  for (const box of holders) {
    const isBare = [...box.children].every((one) => one.matches("[data-dropped], [data-bare]"));
    mark(box, "data-bare", isBare ? "" : undefined);
  }
  const stays = staysOf(held, under);
  const stay = (node: HTMLElement, holder: string, name = "--text") => {
    const own = stays.get(holder);
    if (own === undefined) node.style.removeProperty(name);
    else node.style.setProperty(name, Math.min(own, textIn(holder, size, by)).toFixed(3));
  };
  for (const [group, all] of texts) {
    const isOwn = holderOf(group) === group;
    for (const text of all) {
      mark(text, "data-small", small.includes(group) ? "" : undefined);
      mark(text, "data-tall", tall.includes(group) ? "" : undefined);
      if (isOwn) stay(text, group);
    }
  }
  for (const heading of headings) stay(heading, HEADING, "--heading");
  lists.forEach((list, i) => {
    showRows(list, rows[i] ?? Number.POSITIVE_INFINITY);
    showLines(list, lines[i]);
    showColumns(list);
    stay(list, `list ${i}`);
  });
  mark(body, "data-too-small", isTooSmall ? "" : undefined);
  mark(body, "data-sought", isSought ? "" : undefined);
  const detail: Fitted = { isTooSmall: isTooSmall === true, isUntitled: gone.includes(TITLE) };
  if (!isSought) body.dispatchEvent(new CustomEvent(FITTED, { detail, bubbles: true, composed: true }));
}

/** Parts that came into a card later, drawn as those that were there. Lists show as many rows as before. */
export const putAgain = (parts: Parts, answer: Answer) =>
  put(parts, { ...answer, rows: parts.lists.map(roomOf), lines: parts.lists.map(linesOf) });

/** How many rows of each list there is room for, and never more than the answer has. */
const countIn = ({ lists }: Parts, { most = [] }: Answer) =>
  lists.map((list, i) => Math.min(countRows(list), most[i] ?? Number.POSITIVE_INFINITY));

/** Counts the rows of the lists again, at the size they have. Where not even one has room, its texts end after fewer lines. */
export function* recount(parts: Parts, answer: Answer): Generator<void, Answer> {
  let now: Answer = { ...answer, rows: answer.most ?? [], lines: [] };
  for (;;) {
    put(parts, now);
    yield;
    const { lines: had } = now;
    const rows = countIn(parts, now);
    const lines = parts.lists.map((list, i) => (rows[i] === 0 ? fewerLines(list) : undefined) ?? had[i]);
    yield;
    if (lines.every((most, i) => most === had[i])) {
      now = { ...now, rows };
      put(parts, now);
      return now;
    }
    now = { ...now, lines };
  }
}

/** A card as it is, with all of it. */
const NONE: Answer = { size: 1, gone: [], rows: [], lines: [], small: [], tall: [], held: [] };
/** What a card says that has no room for what is on it. */
const TOO_SMALL: Answer = { ...NONE, isTooSmall: true };
/** A card of which the size can't be found: all of it, as large as it usually is. */
export const plain = (scale: number): Answer => ({ ...NONE, size: scale });

/** Draws it with all rows, has it laid out, and says how many there is room for. */
function* look(parts: Parts, answer: Answer): Generator<void, number[]> {
  const { most } = answer;
  // Those that leave out what has no room take from each other until all have it.
  const loose = parts.lists.map((list, i) => (most && isLoose(list) ? most[i] : undefined));
  put(parts, { ...answer, rows: most ?? answer.rows });
  yield;
  const count = () => countIn(parts, answer).map((rows, i) => loose[i] ?? rows);
  const counted = count();
  const across = parts.lists.map((list, i) => (isAcross(list) ? counted[i] : Number.POSITIVE_INFINITY));
  if (parts.lists.some((list, i) => across[i] < itemsOf(list).length)) {
    // How many there are of these depends only on the width, and the line for the others takes some of their height.
    yield;
    parts.lists.forEach((list, i) => {
      showRows(list, across[i]);
    });
    yield;
  }
  return count();
}

/** A size at which it all has room, and what is the most it could still have. */
interface Base {
  low: number;
  high: number;
  answer: Answer;
  /** How many px of its texts can't be seen also at this size. */
  off: number;
  /** How much of it can't be seen that should be: labels that are cut, boxes of which all went, and places of a field. */
  lost: number;
  /** How many of those are boxes of which all went. */
  bare: number;
  /** Something on it says nothing any more. */
  isPoor: boolean;
  /** The least each drawing keeps of its size. */
  least: ReturnType<typeof leastOf>;
  /** How much too near to its edge what is in each tile comes. */
  pads: ReturnType<typeof intoPads>;
}

interface Mended {
  next: Answer;
  /** It looks like that already, or it has to be looked at: something went that is only beside a text that isn't whole, or anything else. */
  way: "done" | "beside" | "other";
}

/** The size at which each of the labels would be whole, told from how much of it is cut now. */
function wholeAt(parts: Parts, groups: string[], held: Answer["held"], least: Answer["held"]): Answer["held"] {
  return groups.map((group, i) => {
    const [holder, now] = held[i];
    return isLabel(group) ? [holder, Math.max(now * shareSeen(parts, group), least[i][1])] : held[i];
  });
}

/** Whether it is or has the list in which this name stands: a list isn't given up for one name that is cut. */
const isListOf = (node: Element, name: Element) => {
  const list = name.matches("[data-live]") ? name.closest(".list") : null;
  return list !== null && node.contains(list);
};

/**
 * What to try next at this size, told from how it looks now: smaller texts, and without what makes room for the rest. Nothing when it has
 * no room at this size.
 */
function mended(parts: Parts, answer: Answer, rows: number[]): Mended | undefined {
  const { size, gone, small } = answer;
  const drops = parts.drops.filter(([order]) => order !== TITLE && !gone.includes(order));
  const { body, leastRows } = parts;
  const lacks = inAll([...lacksIn(parts, true), ...shortIn(parts, rows)], body, {
    rows: leastRows,
    of: leastOfList(leastRows),
  });
  const more = lacks.length > 0 ? shed(lacks, drops) : [];
  if (!more) return undefined;
  const cut = [...cutIn(parts)];
  const isShort = (group: string) => cutsIn(parts, [group]).some((lack) => !hasRoom(lack, nodesOf(more, drops)));
  const added = cut.filter((group) => !small.includes(group) && isShort(group));
  const all = [...small, ...added];
  const smaller = { ...answer, small: all, held: added.length > 0 ? heldAt(all, size) : answer.held };
  const isSmaller = added.some((group) => canShrink(parts, group));
  if (more.length > 0 || isSmaller) return { next: { ...smaller, gone: [...gone, ...more] }, way: "other" };
  // They are a step smaller already: labels can be as small as they have to, then the smallest there is, and after that what is beside them
  // goes. Each is tried once, as a label in a gauge has the size the gauge gives it.
  const least = heldAt(all, size, SMALLEST);
  const isLeast = least.every(([, own], i) => own === smaller.held[i]?.[1]);
  if (!isLeast && labelsCut(parts) > 0 && cut.some((group) => isLabel(group) && canShrink(parts, group))) {
    const whole = answer.isTight ? least : wholeAt(parts, all, smaller.held, least);
    return { next: { ...smaller, held: whole, isTight: true }, way: "other" };
  }
  const beside = cutsIn(parts, cut).flatMap((lack) => {
    const may = drops.filter(([, node]) => !isListOf(node, lack.node));
    return shed([lack], may) ?? [];
  });
  return { next: { ...smaller, gone: [...gone, ...new Set(beside)] }, way: beside.length > 0 ? "beside" : "done" };
}

/** How many boxes have nothing left in them, and how many tables went. */
const bareIn = ({ holders, lists }: Parts) =>
  holders.filter((box) => box.matches("[data-bare]")).length +
  lists.filter((list) => list.matches(".table[data-dropped]")).length;

const pxOf = (cuts: ReturnType<typeof cutsIn>) => cuts.reduce((sum, { by }) => sum + by, 0);

/**
 * Looks for how all of it has room at one size: `low`. With `isFewer`, what stands on one line becomes fewer: before anything of it goes
 * where the list leaves out what has no room, and else when nothing else helps.
 */
function* mend(
  parts: Parts,
  low: number,
  high: number,
  small: string[],
  isFewer = false,
): Generator<void, Base | undefined> {
  const whole: Answer = {
    ...NONE,
    isSought: true,
    gone: parts.gone ?? [],
    size: low,
    small,
    held: heldAt(small, low),
    most: isFewer ? allAcross(parts) : undefined,
  };
  let answer = whole;
  let before: (Base & { short: number }) | undefined;
  for (;;) {
    const rows = yield* look(parts, answer);
    const found = mended(parts, answer, rows);
    const cuts = cutsIn(parts, [...cutIn(parts)]);
    const [labels, places, bare] = [labelsCut(parts), placesLost(parts, rows), bareIn(parts)];
    const most = isFewer ? fewerAcross(parts, !found) : undefined;
    const base = {
      low,
      high,
      off: pxOf(cuts),
      lost: labels + bare + places,
      bare,
      isPoor: places > 0 || isUseless(parts),
      short: cuts.length,
      answer: { ...answer, rows, tall: tallIn(parts) },
      least: leastOf(parts),
      pads: intoPads(parts),
    };
    yield;
    if (most) {
      // What went for the others may have room beside fewer of them.
      const { small, held, most: had = [] } = answer;
      [answer, before] = [{ ...whole, small, held, most: most.map((count, i) => Math.min(count, had[i])) }, undefined];
      continue;
    }
    if (!found) return undefined;
    // What went to make room for a text, and didn't, comes back: but first more may go for a label that is cut, or where little is missing.
    const isInVain = before !== undefined && base.short >= before.short;
    // A name in a list is as long as it is: nothing more goes for that.
    const isNearly =
      before !== undefined && base.off < before.off * NEARLY && !cuts.some(({ node }) => node.closest(".list"));
    if (isInVain && !((labels > 0 || isNearly) && found.way === "beside")) return before;
    answer = found.next;
    if (found.way === "done") return { ...base, answer: { ...base.answer, small: answer.small, held: answer.held } };
    if (!isInVain) before = found.way === "beside" ? base : undefined;
  }
}

/**
 * Finds how a card is drawn, a little larger or smaller than it would be by `scale`. `isSmall`: it is smaller than its widget is made for,
 * so it is only shown when all on it still says something. One that isn't always shows what it can of its lists. Undefined: nobody says
 * what the widget is made for.
 */
export function* find(body: HTMLElement, scale: number, isSmall: boolean | undefined): Generator<void, Answer> {
  const usual = yield* findUsual(body, Math.min(scale, 1), isSmall);
  if (scale <= 1 || usual.isTooSmall) return usual;
  // Whether there is room for its title is known by now, so each size is looked for once.
  const parts = { ...partsIn(body), gone: usual.gone.filter((order) => order === TITLE) };
  put(parts, usual);
  yield;
  const had = seenIn(parts);
  yield;
  // What was asked for, or as near to it as there is room.
  for (const wanted of [scale, ...LESS.filter((less) => less < scale)]) {
    const answer = yield* findOf(parts, wanted, isSmall);
    if (answer.isTooSmall) continue;
    put(parts, answer);
    yield;
    const isLarger = isLargerIn(seenIn(parts), had, Math.min(CLOSE, 1 + (wanted - 1) / 2));
    yield;
    if (isLarger) return answer;
  }
  // It is as large as it gets.
  return usual;
}

/** What can be seen of it, how large each text and number is written, in px, and how much of each text is cut. */
function seenIn({ body }: Parts) {
  // How many more a list has is said only where it leaves some out, and a drawing is one thing.
  const all = [...body.querySelectorAll<HTMLElement>(":not(.more, .more *, svg *)")].filter((node) =>
    node.checkVisibility(),
  );
  const written = all.filter((node) => node.matches(".text, .value"));
  return {
    all: new Set(all),
    sizes: new Map(written.map((node) => [node, Number.parseFloat(getComputedStyle(node).fontSize)])),
    cut: new Map(written.filter((node) => node.matches(".text")).map((node) => [node, cutOff(node)])),
  };
}

/** Of a size less than this is only how the browser counts. */
const SAME = 0.99;
/** Whether something is larger than it was by so much, and all is still there, with no text smaller or cut that wasn't. */
function isLargerIn(now: ReturnType<typeof seenIn>, had: ReturnType<typeof seenIn>, by: number): boolean {
  if ([...had.all].some((node) => !now.all.has(node))) return false;
  if ([...now.cut].some(([node, off]) => off > (had.cut.get(node) ?? 0))) return false;
  const grown = [...now.sizes].map(([node, px]) => px / (had.sizes.get(node) ?? px));
  return grown.every((one) => one > SAME) && grown.some((one) => one > by);
}

/** The title that somebody gave it stays, with less or smaller parts under it, unless nothing of the widget is left there. */
function* findUsual(body: HTMLElement, scale: number, isSmall: boolean | undefined): Generator<void, Answer> {
  const parts = partsIn(body);
  const answer = yield* findOf(parts, scale, isSmall);
  const isTitled = parts.drops.some(([order]) => order === TITLE);
  if (!isTitled || !(yield* isEmptied(parts, answer))) return answer;
  const untitled = yield* findOf({ ...parts, gone: [TITLE] }, scale, isSmall);
  return (yield* isEmptied(parts, untitled)) ? answer : untitled;
}

/** Whether nothing can be seen under its title, or not all places of a field, such as the days of a month. */
function* isEmptied(parts: Parts, answer: Answer): Generator<void, boolean> {
  if (answer.isTooSmall) return true;
  put(parts, answer);
  yield;
  const isLost = placesLost(parts, answer.rows) > 0 || !hasContent(parts);
  yield;
  return isLost;
}

function* findOf(parts: Parts, scale: number, isSmall: boolean | undefined): Generator<void, Answer> {
  const isLeaving = parts.lists.some(isLoose);
  let good = isLeaving ? yield* mend(parts, scale, LARGEST * scale, []) : yield* bestOf(parts, scale);
  if (isLeaving && !(good && isAllThere(parts, good))) good = (yield* fewerOf(parts, scale)) ?? good;
  if (!good && isSmall === false && parts.lists.length > 0) good = yield* leastFor(parts, scale);
  if (!good || (isSmall && good.isPoor)) return TOO_SMALL;
  const answer = { ...(yield* grow(parts, yield* offEdges(parts, good), scale)), isSought: undefined };
  // The messages take as many lines as they have only now.
  return parts.hasMessages || answer.rows.includes(0) ? yield* recount(parts, answer) : answer;
}

/** Whether nothing is left out or cut of the lists that would rather leave out whole items. */
const isAllThere = ({ lists, drops }: Parts, { answer, off }: Base) =>
  off === 0 &&
  lists.every(
    (list, i) =>
      !isLoose(list) ||
      (answer.rows[i] === itemsOf(list).length && !nodesOf(answer.gone, drops).some((node) => list.contains(node))),
  );

/**
 * A size for a list that has no room for what is worth a list: one row, or fewer beside each other than it says there would be, and if need
 * be only as much of one row as can be seen.
 */
function* leastFor(parts: Parts, scale: number): Generator<void, Base | undefined> {
  return (
    (yield* mend({ ...parts, leastRows: 1 }, SMALLEST, scale, [], true)) ??
    (yield* mend({ ...parts, leastRows: 0 }, SMALLEST, scale, [], true))
  );
}

const sizesFrom = (scale: number) => [scale, TIGHT, SMALLEST].filter((size, i) => i === 0 || size < scale);

/**
 * The largest of a few sizes at which it has room with fewer items. Its texts are never made small only to show one more, but they are for
 * a list that would show none, and for a label that is cut.
 */
function* fewerOf(parts: Parts, scale: number): Generator<void, Base | undefined> {
  let high = LARGEST * scale;
  let good: (Base & { empty: number }) | undefined;
  for (const low of sizesFrom(scale)) {
    const base = yield* mend(parts, low, high, [], true);
    const empty = base ? emptyIn(parts, base) : 0;
    if (base && (!good || empty < good.empty || (empty === good.empty && base.lost < good.lost)))
      good = { ...base, empty };
    if (good && good.empty === 0 && good.lost === 0) break;
    high = low;
  }
  return good;
}

/** How many of the lists that leave out items show none. */
const emptyIn = ({ lists, drops }: Parts, { answer }: Base) =>
  lists.filter(
    (list, i) =>
      isLoose(list) &&
      itemsOf(list).length > 0 &&
      (answer.rows[i] === 0 || nodesOf(answer.gone, drops).some((node) => node.contains(list))),
  ).length;

/** The largest of a few sizes at which all has room, or a smaller one that shows more of it. */
function* bestOf(parts: Parts, scale: number): Generator<void, Base | undefined> {
  let high = LARGEST * scale;
  let good: Base | undefined;
  for (const low of sizesFrom(scale)) {
    const had = good;
    const base = yield* mend(parts, low, high, had?.answer.small ?? []);
    if (base && (!had || base.lost < had.lost)) good = base;
    // One in which something is cut is made smaller once, for when that shows more of it, and one with a box of which all went until some
    // of it stays.
    if ((had && !good?.bare) || good?.lost === 0) break;
    high = low;
  }
  return good;
}

/** Where something comes too near to the edge of its tile, a smaller size from which to look for the largest at which it doesn't, or less. */
function* offEdges(parts: Parts, base: Base): Generator<void, Base> {
  const { low, answer, off, pads } = base;
  if (low <= SMALLEST || pads.every((by) => by <= 1)) return base;
  const size = Math.max(low * TIGHT, SMALLEST);
  put(parts, { ...answer, size });
  yield;
  const now = intoPads(parts);
  const isBetter = Math.max(...now) < Math.max(...pads) - 1 && now.every((by, i) => by <= pads[i]);
  const isWhole = lacksIn(parts, false).length === 0 && pxOf(cutsIn(parts, [...cutIn(parts)])) < off + 1;
  yield;
  return isBetter && isWhole ? { ...base, low: size, high: low, pads: now } : base;
}

/** The largest size between the two at which all has room. */
function* grow(
  parts: Parts,
  { low, high, answer: found, off, least, pads }: Base,
  scale: number,
): Generator<void, Answer> {
  const answer = scale > 1 ? { ...found, by: scale } : found;
  const held = new Map(answer.held);
  let [good, bad, tall] = [low, high, answer.tall];
  // Those that had their room at the size that is good.
  let roomy: string[] = [];
  let isAgain = false;
  while (bad / good > CLOSE) {
    const [size, tried] = [Math.sqrt(good * bad), tall];
    put(parts, { ...answer, size, tall, held: [...held] });
    yield;
    const now = [...cutIn(parts)];
    const more = now.filter((group) => !held.has(holderOf(group)));
    const isRoomy = lacksIn(parts, false).length === 0 && holdsSize(parts, least) && keepsPads(parts, pads);
    // What was whole stays whole, and a number doesn't grow into the name it has.
    const fits = isRoomy && now.every((group) => answer.small.includes(group)) && pxOf(cutsIn(parts, now)) < off + 1;
    tall = isRoomy ? [...new Set([...tall, ...tallIn(parts)])] : tall;
    // A text that has no more room stays at the size it had, and it is looked at once more with that.
    isAgain = isRoomy && !isAgain && more.length > 0;
    if (isAgain) for (const group of more) held.set(holderOf(group), textIn(group, good, answer.by));
    else if (fits) [good, roomy] = [size, tried];
    else bad = size;
    yield;
  }
  // Labels that got the room of two lines after that are looked at once more.
  if (tall.length > roomy.length) {
    put(parts, { ...answer, size: good, tall, held: [...held] });
    yield;
    if (lacksIn(parts, false).length > 0 || !keepsPads(parts, pads)) tall = roomy;
    yield;
  }
  return { ...answer, size: good * Math.min(scale, 1), tall, held: [...held] };
}
