// A box as CSS. What CSS has no way for, such as a cut corner, gets the plain thing that is nearest to it until surface.ts has drawn it at
// its real size.
import type { Box, Line, LineStyle, Shadow, Shadows } from "../../formats/types";
import type { Palette } from "./colors";
import { firstOf, isGradient, stopsOf } from "./gradient";
import { backgroundRules, filling, type Pictures, paint, within } from "./paint";
import { type Corner, cornersOf } from "./shape";

/** Properties of a sheet and their values. */
export type Rules = Record<string, string>;

/** More than half of any box: both ends of it are round then. */
const PILL = "9999px";

/** A corner as CSS has it: how wide and how high it is. */
function radius({ isPair, across, down, isShare }: Corner): [across: string, down: string] {
  const long = (size: number, isShare: boolean) => (isShare ? `${size * 100}%` : `${size}px`);
  if (isPair) return [long(across, isShare[0]), long(down, isShare[1])];
  // One share is of the shorter side, and CSS only has that for half of it.
  const size = isShare[0] && across >= 0.5 ? PILL : long(across, isShare[0]);
  return [size, size];
}

/** One that CSS hasn't: cut, or round by a share of the shorter side. */
const isOddCorner = ({ kind, isPair, across, isShare }: Corner) =>
  across > 0 && (kind !== "round" || (!isPair && isShare[0] && across < 0.5));

const SIDES = { top: [0, 1], right: [-1, 0], bottom: [0, -1], left: [1, 0] } as const;
type Side = keyof typeof SIDES;

export const styled = (line: Line): LineStyle | null => (typeof line === "string" ? { color: line } : line);

interface Edge {
  /** A line drawn as shadows inside the box, so a state that has one moves nothing. */
  shadows: string[];
  outline?: string;
  width: number;
}

function edge(line: Line, palette: Palette): Edge | undefined {
  const given = styled(line);
  if (given === null) return { shadows: [], width: 0 };
  if (typeof given !== "object") return undefined;
  const { style = "solid", sides } = given;
  if (isGradient(given.color) && !stopsOf(given.color, "own", palette)) return undefined;
  const [color, width] = [paint(firstOf(given.color), "own", palette), within(given.width ?? 1, 0, 40)];
  if (!color || width === undefined || !["solid", "dashed", "dotted", "double"].includes(style)) return undefined;
  const isRound = sides === undefined || new Set(sides).size === 4;
  if (isRound && (style === "dashed" || style === "dotted"))
    return { shadows: [], outline: `${width}px ${style} ${color}`, width };
  if (isRound) return { shadows: [`inset 0 0 0 ${width}px ${color}`], width };
  if (!sides.every((side) => Object.hasOwn(SIDES, side))) return undefined;
  const shadows = sides.map((side: Side) => {
    const [x, y] = SIDES[side];
    return `inset ${x * width}px ${y * width}px 0 0 ${color}`;
  });
  return { shadows, width: 0 };
}

const shadowsOf = (shadow: Shadows | undefined): Shadow[] => (shadow ? [shadow].flat() : []);

/** `under` is how wide a line lies on the inside of the box: what falls inward begins at it. */
export function shadowing(all: Shadows | undefined, palette: Palette, under = 0): string[] | undefined {
  const made = shadowsOf(all).map(({ x, y, blur, spread, color, inside }) => {
    const found = paint(color, "own", palette);
    const sizes = [
      within(x ?? 0, -200, 200),
      within(y ?? 0, -200, 200),
      within(blur ?? 0, 0, 200),
      within((within(spread ?? 0, -100, 100) ?? Number.NaN) + (inside ? under : 0), -100, 140),
    ];
    if (!found || sizes.includes(undefined)) return undefined;
    return `${inside ? "inset " : ""}${sizes.map((size) => `${size}px`).join(" ")} ${found}`;
  });
  return made.includes(undefined) ? undefined : (made as string[]);
}

export function glowing(glow: Box["glow"], palette: Palette): string[] | undefined {
  if (!glow) return [];
  const [color, size] = [paint(glow.color, "own", palette), within(glow.size, 0, 100)];
  return color && size !== undefined ? [`0 0 ${size}px ${color}`] : undefined;
}

/** A card that is small has less room to give away. card.tsx says how much. */
function padding(pad: Box["pad"], isCard: boolean): string | undefined {
  const all = [pad].flat().map((one) => within(one, 0, 200));
  if (all.includes(undefined) || (all.length !== 1 && all.length !== 4)) return undefined;
  return all.map((one) => (isCard ? `min(${one}px, var(--most-pad, ${one}px))` : `${one}px`)).join(" ");
}

/** A colour of a card's surface, as solid as the card is. */
const solid = (color: string) => `color-mix(in srgb, ${color} var(--solid, 100%), transparent)`;

/** What a box is drawn with. */
export interface Painting {
  palette: Palette;
  pictures?: Pictures;
  isCard?: boolean;
}

/**
 * The CSS of `box` for these of its fields. The line, the shadows and the glow are one property, so with any of them all three are
 * written. A field that can't be drawn isn't there.
 */
export function boxRules(box: Box, fields: Iterable<string>, { palette, pictures, isCard = false }: Painting): Rules {
  const has = new Set(fields);
  const rules: Rules = {};
  if (has.has("fill") && box.fill !== undefined) {
    const fill = filling(box.fill, "own", palette, { pictures, solid: isCard ? solid : undefined });
    if (fill) Object.assign(rules, backgroundRules(fill));
  }
  if (has.has("corners")) {
    const all = cornersOf(box)?.map(radius);
    if (all)
      rules["border-radius"] = `${all.map(([across]) => across).join(" ")} / ${all.map(([, down]) => down).join(" ")}`;
  }
  if (["line", "shadow", "glow"].some((field) => has.has(field))) {
    const line = edge(box.line ?? null, palette);
    const [falls, glow] = [shadowing(box.shadow, palette, line?.width), glowing(box.glow, palette)];
    rules["box-shadow"] = [...(line?.shadows ?? []), ...(falls ?? []), ...(glow ?? [])].join(", ") || "none";
    if (has.has("line")) {
      rules.outline = line?.outline ?? "none";
      rules["outline-offset"] = line?.outline ? `-${line.width}px` : "0px";
    }
  }
  if (has.has("pad") && box.pad !== undefined) {
    const pad = padding(box.pad, isCard);
    if (pad) rules.padding = pad;
  }
  const glass = has.has("glass") ? within(box.glass, 0, 24) : undefined;
  // A display on which nothing is blurred has a word for all of it: see engine.css.
  if (glass !== undefined) {
    rules["backdrop-filter"] = glass > 0 ? `var(--glass, blur(${glass}px))` : "none";
    // For a card with an effect between it and its text: see effects.css.
    if (isCard) rules["--own-glass"] = rules["backdrop-filter"];
  }
  return rules;
}

const FINE: Record<string, (box: Box, palette: Palette) => unknown> = {
  fill: ({ fill }, palette) => filling(fill as NonNullable<Box["fill"]>, "own", palette),
  line: ({ line }, palette) => edge(line as Line, palette),
  corners: cornersOf,
  shadow: ({ shadow }, palette) => shadowing(shadow, palette),
  glow: ({ glow }, palette) => glowing(glow, palette),
  pad: ({ pad }) => padding(pad, false),
  hand: ({ hand }) => within(hand, 0, 3) !== undefined,
  turn: ({ turn }) => [turn].flat().every((one) => within(one, -3, 3) !== undefined),
  glass: ({ glass }) => within(glass, 0, 24) !== undefined,
  decor: ({ decor }) => Array.isArray(decor),
};
/** Whether this field of the box is something that is known. */
export const isFine = (box: Box, field: string, palette: Palette) =>
  Object.hasOwn(FINE, field) && Boolean(FINE[field](box, palette));

/** A line that CSS has only for all four sides, or not at all, or in one colour. */
function isOddLine(line: Line | undefined): boolean {
  const { style = "solid", sides, color } = (line && styled(line)) || {};
  return (
    isGradient(color) || style === "double" || (style !== "solid" && sides !== undefined && new Set(sides).size < 4)
  );
}

/** Whether its surface has to be drawn: CSS has nothing for it. */
export const isDrawn = (box: Box) =>
  Boolean(cornersOf(box)?.some(isOddCorner)) ||
  isOddLine(box.line) ||
  Boolean(within(box.hand, 0, 3)) ||
  [box.turn ?? 0].flat().some((turn) => within(turn, -3, 3));

/** Whether anything of it is drawn: its surface, or what lies on it. */
export const isDressed = (box: Box) => isDrawn(box) || Boolean(box.decor?.length);
