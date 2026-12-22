// What an effect is told of the cards, read from the page as it is drawn: where they are and where their text stands, never what it says.
import { MOST_TEXTS } from "./limits";
import type { Box, CardTold, Size } from "./messages";

const TEXTS = '[data-part="title"], [data-part="label"], [data-part="number"]';

const near = (px: number) => Math.round(px * 10) / 10;

export interface Read {
  cards: CardTold[];
  /** The card at each of their places. */
  nodes: HTMLElement[];
  /** Those whose text can't be over a picture that lies on them. */
  closed: (Box & { round: number })[];
}

/** `quiet` are the ids of the cards without effects, and `variants` how many looks the theme deals out to its cards. */
export function readCards(
  stage: HTMLElement,
  { quiet, variants, load }: { quiet: Set<string>; variants: number; load: (card: string) => number },
): Read {
  const at = stage.getBoundingClientRect();
  // The page can be drawn smaller than it is.
  const zoom = stage.offsetWidth / at.width || 1;
  const read: Read = { cards: [], nodes: [], closed: [] };
  for (const [i, node] of [...stage.querySelectorAll<HTMLElement>(".card")].entries()) {
    const box = { x: node.offsetLeft, y: node.offsetTop, w: node.offsetWidth, h: node.offsetHeight };
    if (quiet.has(node.dataset.card ?? "")) continue;
    const [style, round] = [getComputedStyle(node), roundOf(node)];
    if (style.backdropFilter && style.backdropFilter !== "none") read.closed.push({ ...box, round });
    const texts = [...node.querySelectorAll(TEXTS)].flatMap((text): Box[] => {
      const { left, top, width, height } = text.getBoundingClientRect();
      if (width < 1 || height < 1) return [];
      const [x, y] = [near((left - at.left) * zoom), near((top - at.top) * zoom)];
      return [{ x, y, w: near(width * zoom), h: near(height * zoom) }];
    });
    read.nodes.push(node);
    read.cards.push({
      ...box,
      id: read.cards.length,
      variant: variants > 0 ? i % variants : 0,
      state: stateOf(node),
      load: load(node.dataset.card ?? ""),
      round,
      texts: texts.slice(0, MOST_TEXTS),
    });
  }
  return read;
}

export const stateOf = (card: HTMLElement) => card.dataset.state ?? "normal";

/** px of the corners of a card. */
export const roundOf = (card: Element) => Number.parseFloat(getComputedStyle(card).borderTopLeftRadius) || 0;

/** All of the page but these cards, for clip-path. Without any it is empty. */
export function without(cards: (Box & { round: number })[], { width, height }: Size): string {
  if (cards.length === 0) return "";
  const holes = cards.map(({ x, y, w, h, round }) => {
    const r = Math.min(round, w / 2, h / 2);
    const [across, down, turn] = [w - r * 2, h - r * 2, `a${r} ${r} 0 0 1`];
    const top = `M${x + r} ${y}h${across}${turn} ${r} ${r}v${down}${turn} ${-r} ${r}`;
    return `${top}h${-across}${turn} ${-r} ${-r}v${-down}${turn} ${r} ${-r}z`;
  });
  return `path(evenodd, "M0 0H${width}V${height}H0z${holes.join("")}")`;
}
