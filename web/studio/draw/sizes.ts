import type { Size } from "../../engine/grid/place.ts";
import type { Widget } from "../../formats/types.ts";
import { USUAL } from "./room.ts";

export const SIZES = [
  { value: "small", title: "Smallest" },
  { value: "usual", title: "Usual" },
  { value: "wide", title: "Wide" },
  { value: "tall", title: "Tall" },
] as const;
export type SizeName = (typeof SIZES)[number]["value"];

/** So many times as wide as high, and the other way round. */
const [WIDE, TALL] = [2.6, 1.7];
/** One that is tall is no wider than this. */
const NARROW = 300;

/** The px a widget is looked at in. The smallest is what it says of itself: whether that works in a theme shows when it is drawn. */
export function sizesOf({ size }: Pick<Widget, "size">): Record<SizeName, Size> {
  const usual = size?.usual ?? size?.min ?? USUAL;
  const small = size?.min ?? usual;
  const isWide = usual.width >= usual.height * WIDE;
  const width = Math.max(small.width, Math.min(usual.width, NARROW));
  return {
    small,
    usual,
    wide: { width: Math.round(isWide ? usual.width * 1.5 : usual.height * WIDE), height: usual.height },
    tall: { width, height: Math.round(Math.max(small.height, width * TALL)) },
  };
}

/** In how many steps the smallest grows to the usual size. */
export const STEPS = 10;
/** After so many steps. */
export function grown(small: Size, usual: Size, steps: number): Size {
  const between = (from: number, to: number) => Math.round(from + (Math.max(from, to) - from) * (steps / STEPS));
  return { width: between(small.width, usual.width), height: between(small.height, usual.height) };
}

/** One with much room, for a widget that is so large on a page. */
export const largeOf = ({ width, height }: Size): Size => ({
  width: Math.round(Math.max(480, width * 1.6)),
  height: Math.round(Math.max(360, height * 1.6)),
});
