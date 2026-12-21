// A box as CSS. What CSS has no way for, such as a cut corner or an ornament, gets the plain thing that is nearest to it, and its name is
// said, so that it can be drawn over it.
import type { Box, Line, LineStyle, Shadow, Shadows } from "../../formats/types";
import type { Palette } from "./colors";
import { filling, paint, within } from "./paint";

/** Properties of a sheet and their values. */
export type Rules = Record<string, string>;

/** More than half of any box: both ends of it are round then. */
const PILL = "9999px";

/** A corner as its width and its height, and whether it is one that CSS has. */
function corner(one: unknown): { across: string; down: string; isOdd: boolean } | undefined {
  const same = (size: string, isOdd = false) => ({ across: size, down: size, isOdd });
  const px = within(one, 0, 1000);
  if (px !== undefined) return same(`${px}px`);
  if (one === "square") return same("0px");
  if (typeof one !== "string") return undefined;
  const [, kind, size, unit, other, otherUnit] =
    /^(squircle|round|cut|notch|scoop) (\d+(?:\.\d+)?)(%?)(?: (\d+(?:\.\d+)?)(%?))?$/.exec(one) ?? [];
  if (kind === undefined) return undefined;
  const isOdd = kind !== "round";
  const long = (number: string, unit: string) => `${within(Number(number), 0, unit ? 100 : 1000)}${unit || "px"}`;
  if (other !== undefined) return { across: long(size, unit), down: long(other, otherUnit), isOdd };
  // One share is of the shorter side, and CSS only has that for half of it.
  if (unit) return Number(size) >= 50 ? same(PILL, isOdd) : same(long(size, unit), true);
  return same(long(size, ""), isOdd);
}

const cornersOf = (box: Box) => {
  const all = [box.corners ?? 0].flat().map(corner);
  const isWhole = (all.length === 1 || all.length === 4) && !all.includes(undefined);
  return isWhole ? (all as NonNullable<(typeof all)[0]>[]) : undefined;
};

const SIDES = { top: [0, 1], right: [-1, 0], bottom: [0, -1], left: [1, 0] } as const;
type Side = keyof typeof SIDES;

const styled = (line: Line): LineStyle | null => (typeof line === "string" ? { color: line } : line);

interface Edge {
  /** A line drawn as shadows inside the box, so a state that has one moves nothing. */
  shadows: string[];
  outline?: string;
  width: number;
  isOdd: boolean;
}

function edge(line: Line, palette: Palette): Edge | undefined {
  const given = styled(line);
  if (given === null) return { shadows: [], width: 0, isOdd: false };
  if (typeof given !== "object") return undefined;
  const { style = "solid", sides } = given;
  const [color, width] = [paint(given.color, "own", palette), within(given.width ?? 1, 0, 40)];
  if (!color || width === undefined || !["solid", "dashed", "dotted", "double"].includes(style)) return undefined;
  const isRound = sides === undefined || new Set(sides).size === 4;
  if (isRound && (style === "dashed" || style === "dotted"))
    return { shadows: [], outline: `${width}px ${style} ${color}`, width, isOdd: false };
  const isOdd = style !== "solid";
  if (isRound) return { shadows: [`inset 0 0 0 ${width}px ${color}`], width, isOdd };
  if (!sides.every((side) => Object.hasOwn(SIDES, side))) return undefined;
  const shadows = sides.map((side: Side) => {
    const [x, y] = SIDES[side];
    return `inset ${x * width}px ${y * width}px 0 0 ${color}`;
  });
  return { shadows, width: 0, isOdd };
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

/**
 * The CSS of `box` for these of its fields. The line, the shadows and the glow are one property, so with any of them all three are
 * written. A field that can't be drawn isn't there.
 */
export function boxRules(box: Box, fields: Iterable<string>, palette: Palette, isCard = false): Rules {
  const has = new Set(fields);
  const rules: Rules = {};
  if (has.has("fill") && box.fill !== undefined) {
    const fill = filling(box.fill, "own", palette, isCard ? solid : undefined);
    if (fill) {
      const { color, images } = fill;
      rules["background-color"] = color;
      rules["background-image"] = images.map(([image]) => image).join(", ") || "none";
      if (images.length > 0) rules["background-size"] = images.map(([, size]) => size).join(", ");
    }
  }
  if (has.has("corners")) {
    const all = cornersOf(box);
    if (all)
      rules["border-radius"] =
        `${all.map(({ across }) => across).join(" ")} / ${all.map(({ down }) => down).join(" ")}`;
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
  if (glass !== undefined) rules["backdrop-filter"] = glass > 0 ? `blur(${glass}px)` : "none";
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

/** The fields of a box that only have something plain in their place. */
export function oddIn(box: Box, palette: Palette): (keyof Box)[] {
  const odd: (keyof Box)[] = [];
  if (box.fill && filling(box.fill, "own", palette)?.isOdd) odd.push("fill");
  if (box.corners !== undefined && cornersOf(box)?.some(({ isOdd }) => isOdd)) odd.push("corners");
  if (box.line && edge(box.line, palette)?.isOdd) odd.push("line");
  if (within(box.hand, 0, 3)) odd.push("hand");
  if ([box.turn ?? 0].flat().some((turn) => within(turn, -3, 3))) odd.push("turn");
  if (box.decor && box.decor.length > 0) odd.push("decor");
  return odd;
}
