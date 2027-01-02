// What somebody chose for one card: its corners, its edge, the room inside, light round it, and how its graphs and bars are drawn. It goes
// over what the theme says, and what the theme draws itself stays whole: see hasCorners.
import type { Box, CardLook, Ornament, Shadow, Style, TextStyle } from "../../formats/types";
import type { Shape } from "../grid/shaped";
import { type Rules, styled } from "./box";
import { contrast, mix } from "./colors";
import { cornersOf, type Size } from "./shape";
import { QUIET, type Whole } from "./whole";

/** How large the light round a card is, in px, and how strong its colour, in per cent. */
const CARD = { soft: { size: 18, color: "accent/45" }, strong: { size: 36, color: "accent/85" } };
const lit = (glow: CardLook["glow"]): Box["glow"] => (!glow || glow === "none" ? null : CARD[glow]);

/** A small thing that stands in the very corner, such as a screw: with another corner it would hang in the air. */
const CORNER = { size: 24, from: 8 };
const isCornerPiece = ({ at, x = 0, y = 0, w, h, clip }: Ornament) =>
  /^[tb][lr]$/.test(at) &&
  !clip &&
  [w, h].every((one) => typeof one === "number" && one <= CORNER.size) &&
  Math.max(Math.abs(Number(x)), Math.abs(Number(y))) <= CORNER.from;

/** Whether the theme draws a frame round its cards. Without its ornaments a card has none. */
export const hasFrame = ({ files }: Pick<Whole, "files">, surface: string | undefined) =>
  (surface ?? "theme") === "theme" && Boolean(files.drawings?.card?.includes("data-slice"));

const boxesOf = ({ styles }: Pick<Whole, "styles">, part: string): Box[] =>
  [...styles].flatMap(([key, { box, vary }]) => (key.split(":")[0] === part ? [box ?? {}, ...(vary ?? [])] : []));
const isCut = (box: Box) => cornersOf(box)?.some(({ kind, across }) => across > 0 && !/^(round|squircle)$/.test(kind));

/** Whether the keys of a rail can have corners of their own here. */
export const takesOnKeys = (whole: Pick<Whole, "styles">): boolean => !boxesOf(whole, "tab").some(isCut);

/** Whether a card can have corners of its own here, and an edge. Not where the theme draws them. */
export function takes(whole: Pick<Whole, "files" | "styles">, surface?: string): { corners: boolean; edge: boolean } {
  if (hasFrame(whole, surface)) return { corners: false, edge: false };
  const boxes = boxesOf(whole, "card");
  const hasPieces = (surface ?? "theme") === "theme" && boxes.some(({ decor }) => decor?.some(isCornerPiece));
  return { corners: !hasPieces && !boxes.some(isCut), edge: true };
}

const isQuiet = (key: string) =>
  key
    .split(":")
    .slice(1)
    .every((state) => QUIET.has(state));

/** How wide a line is, in px. */
const widthOf = (line: Box["line"]) => (line ? Number(styled(line)?.width ?? 1) : 0);

/** The look of a card whose widget says how it is shaped: see grid/shaped.ts. A capsule is one in every theme. */
export type ShapedLook = CardLook & Shape;
/** Undefined: it has none of its own. */
export function shapedLook(look: CardLook | undefined, shape: Shape | undefined): ShapedLook | undefined {
  if (!shape) return look;
  return { ...look, ...shape, ...(shape.isCapsule && { corners: "pill" }) };
}

type Chosen = Pick<ShapedLook, "corners" | "edge" | "glow" | "blur" | "isCapsule" | "square">;
/** What of it counts in this theme. */
export function chosenOn(whole: Whole, look: ShapedLook | undefined, surface?: string): Chosen {
  // Without a surface there is nothing that it could lie behind.
  const blur = surface === "none" ? undefined : look?.blur;
  const { isCapsule, square } = look ?? {};
  if (look?.corners === undefined && look?.edge === undefined) return { glow: look?.glow, blur, square };
  const can = takes(whole, surface);
  return {
    corners: can.corners || isCapsule ? look.corners : undefined,
    edge: can.edge || isCapsule ? look.edge : undefined,
    glow: look.glow,
    blur,
    isCapsule,
    square,
  };
}

/** The corners it has then, in the way the theme rounds its own. */
export function rounded(corners: NonNullable<CardLook["corners"]>, box: Box): Box["corners"] {
  if (corners === "pill") return "round 50%";
  const isSquircle = cornersOf(box)?.every(({ kind }) => kind === "squircle");
  return isSquircle ? `squircle ${corners}` : corners;
}

/** The same corners, but for those that are square. */
function squared(corners: Box["corners"] = 0, square: NonNullable<Shape["square"]>): Box["corners"] {
  const all = [corners].flat();
  return square.map((isSquare, i) => (isSquare ? 0 : all[all.length === 4 ? i : 0])) as Box["corners"];
}

/**
 * One of the boxes a card has in the theme, with what was chosen for it. `key`: the card itself, one of its states, or undefined for a
 * variant. What a theme shows when something is wrong stays, and its edge is never thinner for it.
 */
export function shapedBox(box: Box, key: string | undefined, chosen: Chosen): Box {
  const { corners, edge, glow, blur, isCapsule, square } = chosen;
  const next = { ...box };
  if (isCapsule && box.decor) next.decor = box.decor.filter((one) => !isCornerPiece(one));
  if (key === "card") {
    if (corners !== undefined) next.corners = rounded(corners, box);
    if (square) next.corners = squared(next.corners, square);
    if (edge !== undefined) next.line = edge === 0 ? null : { color: "line", ...styled(box.line ?? null), width: edge };
    if (glow !== undefined) next.glow = lit(glow);
    if (blur !== undefined) next.glass = blur;
    return next;
  }
  const isLoud = key !== undefined && !isQuiet(key);
  if (corners !== undefined || square) delete next.corners;
  if (blur !== undefined) delete next.glass;
  if (edge !== undefined && next.line !== undefined) {
    const own = isLoud ? styled(next.line) : null;
    if (own) next.line = { ...own, width: Math.max(widthOf(own), edge) };
    else delete next.line;
  }
  if (glow !== undefined && !(isLoud && next.glow)) delete next.glow;
  return next;
}

/** The whole style of a card in one state. */
export const shaped = (style: Style, key: string, chosen: Chosen): Style => ({
  ...style,
  box: shapedBox(style.box ?? {}, key, chosen),
  vary: style.vary?.map((one) => shapedBox(one, undefined, chosen)) as Style["vary"],
});

/** Some themes have the light round their numbers as a shadow that falls nowhere. */
const isLight = ({ x = 0, y = 0, blur = 0 }: Shadow) => x === 0 && y === 0 && blur !== 0;
const shadowsOf = ({ shadow }: TextStyle) => [shadow ?? []].flat();

/** Numbers, and text as large as those, such as the time on a clock. */
const LIT = /^(number\b|title:big$)/;
/** The numbers without the theme's light round them, but for what a state says by it. */
function unlit(styles: Map<string, Style>) {
  for (const [key, style] of styles) {
    if (!LIT.test(key) || !isQuiet(key) || !style.text) continue;
    const { glow: _, ...text } = style.text;
    const shadow = shadowsOf(text).filter((one) => !isLight(one)) as TextStyle["shadow"];
    // One that says nothing of it still has to say so, over the theme's sheet.
    const isSaid = text.shadow !== undefined || key === "number";
    styles.set(key, { ...style, text: { ...text, ...(isSaid && { shadow }) } });
  }
}

/** How much of what can be the soft light round the numbers has, and how much of a light is seen right at a letter. */
const [SOFT, SEEN] = [0.65, 0.75];
/** The contrast a text keeps on that light, a large one and what only stands beside it, or most of what it has without any. */
const [NEED, NEED_LARGE, KEPT] = [4.5, 3, 0.9];

/** Something written, on what it can stand. */
export interface Written {
  color: string;
  on: string;
  /** It is large, in the colour of its light, or only stands beside the number, as its unit does. */
  isLax?: boolean;
}

/**
 * The light round numbers, in this colour. As a filter: a number is cut off at its line, and its shadow with it. It is as strong as all that
 * is written there can still be read on it: where both are as light as each other that is little.
 */
export function shining(
  glow: CardLook["numberGlow"],
  { light, css }: { light: string; css: string },
  written: Written[],
): Rules | undefined {
  if (!glow || glow === "none") return undefined;
  // Strong is two of them, one on the other.
  const seen = (share: number) => (glow === "soft" ? SEEN * share : 1 - (1 - SEEN * share) ** 2);
  const isRead = (share: number) =>
    written.every(({ color, on, isLax }) => {
      const need = Math.min(isLax ? NEED_LARGE : NEED, contrast(color, on) * KEPT);
      return contrast(color, mix(on, light, seen(share))) >= need;
    });
  let share = 1;
  while (share > 0 && !isRead(share)) share = Math.max(share - 0.02, 0);
  if (glow === "soft") share *= SOFT;
  const color = `color-mix(in srgb, ${css} ${Math.round(share * 100)}%, transparent)`;
  const far = (px: number) => `drop-shadow(0 0 ${px}px ${color})`;
  return { filter: glow === "soft" ? far(5) : `${far(2)} ${far(7)}` };
}

/** The least that is seen as an area under a line, in per cent. */
const [FAINT, FILL] = [6, 14];
/** The theme as this card has it: all but its own box, which has less when its surface has. */
export function lookedAt(whole: Whole, look: CardLook | undefined): Whole {
  if (!look) return whole;
  const { graph, graphGlow, ringThick, bar, thick, numberGlow } = look;
  const styles = new Map(whole.styles);
  if (numberGlow) unlit(styles);
  const { trend, rings, bar: bars } = whole.elements;
  const isFaint = graph === "area" && (trend?.fill ?? FILL) < FAINT;
  return {
    ...whole,
    styles,
    elements: {
      ...whole.elements,
      trend: {
        ...trend,
        ...(graph && { style: graph, ...(isFaint && { fill: FILL }) }),
        ...(graphGlow && { glow: graphGlow }),
      },
      rings: { ...rings, ...(ringThick !== undefined && { thick: ringThick }) },
      bar: { ...bars, ...(bar && { style: bar }), ...(thick !== undefined && { thick }) },
    },
  };
}

/** How far a text stays from the line round a card, and what a frame takes, in px. */
const [CLEAR, FRAME] = [2, 10];
/** How far in a text has to be so that a corner takes nothing of it, against the size of the corner. */
const IN: Record<string, number> = { round: 0.293, squircle: 0.293, cut: 0.5, notch: 1, scoop: 0.71 };

/** What every card may leave free at its edge, in px, and the most of its shorter side that a theme and somebody can, as a share. */
const [USUAL, THEIRS, MOST] = [14, 0.12, 0.2];
/** The most room at its edge that a theme gives a card whose shorter side is so long, in px. */
export const mostOfTheirs = (short: number) => Math.max(USUAL, Math.round(short * THEIRS));
/** The most that somebody can choose. */
export const mostPad = (short: number) => Math.max(USUAL, Math.round(short * MOST));

/** The padding of a card with a look of its own, from the top clockwise, and how much smaller that makes it for its widget. */
export interface Padded {
  pad: string;
  less: Size;
}

/**
 * A side on which the theme leaves more free for its drawings keeps as much more, a thicker edge takes nothing of the room, and round
 * corners have what they need. `theirs` is the box as the theme has it. Undefined: all is as there.
 */
export function padded(
  theirs: Box,
  box: Box,
  { look, size, isFramed }: { look: CardLook; size: Size; isFramed: boolean },
): Padded | undefined {
  const isOwn = look.edge !== undefined && widthOf(box.line) !== widthOf(theirs.line);
  const isRound = look.corners !== undefined && box.corners !== theirs.corners;
  if (look.pad === undefined && !isOwn && !isRound) return undefined;
  const short = Math.min(size.width, size.height);
  const [most, own] = [mostOfTheirs(short), mostPad(short)];
  const sides = [theirs.pad ?? 0].flat().map(Number);
  const all = sides.length === 4 ? sides : [sides[0], sides[0], sides[0], sides[0]];
  const least = Math.min(...all);
  const more = Math.max(widthOf(box.line) - widthOf(theirs.line), 0);
  // No corner is larger than half of the card.
  const corners = (cornersOf(box) ?? []).map(
    ({ kind, across, isShare }) => Math.min(isShare[0] ? across * short : across, short / 2) * IN[kind],
  );
  // Nothing stands on a line, a second one that the theme draws inside, or its frame.
  const inner = [box.shadow ?? []].flat().filter(({ inside, blur }) => inside && !blur);
  const edge = Math.max(widthOf(box.line), ...inner.map(({ spread = 0 }) => Number(spread) + widthOf(box.line)));
  const free = Math.max(isFramed ? FRAME : edge > 0 ? edge + CLEAR : 0, ...corners);
  const now = all.map((side) => {
    const usual = look.pad === undefined ? Math.min(side, most) : Math.min(look.pad + side - least, own);
    // On a small card a wide edge takes some of the room after all, or nothing could stand there.
    return Math.round(Math.max(more > 0 ? Math.min(usual + more, Math.max(usual, own)) : usual, free));
  });
  const [top, right, bottom, left] = now.map((side, i) => side - Math.min(all[i], most));
  return { pad: now.map((side) => `${side}px`).join(" "), less: { width: left + right, height: top + bottom } };
}
