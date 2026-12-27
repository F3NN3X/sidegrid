// What the cards of a page stand on, as colours: so the text on a card that can be seen through moves to where it can be read.
import type { ScreenBackground } from "../../formats/types";
import { contrast, luminance, mix, type Palette, readOnAll } from "./colors";
import { behind, within } from "./paint";
import { behindCards, type Whole } from "./whole";

/** What a picture is made of. */
export interface Tones {
  /** Nearly the darkest and nearly the lightest of it, and all of it together. */
  dark: string;
  light: string;
  all: string;
  /** Something can be seen through it. */
  isClear: boolean;
}

/** A picture is looked at so many px wide and high, and so much of it at each end doesn't count. */
const [SIDE, ENDS] = [24, 0.08];

/** Red, green and blue as the browser draws them when colours are to be so strong. */
function colored([red, green, blue]: number[], strength: number): number[] {
  const grey = 0.213 * red + 0.715 * green + 0.072 * blue;
  return [red, green, blue].map((part) => Math.min(Math.max(grey + (part - grey) * strength, 0), 255));
}

const hex = (parts: number[]) =>
  `#${parts
    .map((part) =>
      Math.round(part ?? 0)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;

interface Way {
  /** So many px wide and high it is looked at. Fewer for one that is blurred. */
  side?: number;
  /** So much of it at each end doesn't count. */
  ends?: number;
  /** How strong its colours are drawn, from 0, which is grey. */
  strength?: number;
}

/** The tones of the picture at this address. Undefined when nobody can tell. */
export async function tonesOf(
  url: string,
  { side = SIDE, ends = ENDS, strength = 1 }: Way = {},
): Promise<Tones | undefined> {
  const picture = new Image();
  picture.src = url;
  try {
    await picture.decode();
    const context = new OffscreenCanvas(side, side).getContext("2d", { willReadFrequently: true });
    if (!context) return undefined;
    context.imageSmoothingQuality = "high";
    context.drawImage(picture, 0, 0, side, side);
    const { data } = context.getImageData(0, 0, side, side);
    const all = Array.from({ length: side * side }, (_, i) => [...data.subarray(i * 4, i * 4 + 4)]);
    const solid = all.filter(([, , , alpha]) => alpha > 127).map((one) => colored(one, strength));
    if (solid.length === 0) return undefined;
    const sorted = solid.map(hex).sort((a, b) => luminance(a) - luminance(b));
    const end = Math.floor(sorted.length * ends);
    const mean = [0, 1, 2].map((i) => solid.reduce((sum, one) => sum + one[i], 0) / solid.length);
    return {
      dark: sorted[end],
      light: sorted[sorted.length - 1 - end],
      all: hex(mean),
      isClear: all.some(([, , , alpha]) => alpha < 250),
    };
  } catch {
    return undefined;
  }
}

const HEX = /^#[0-9a-f]{6}$/i;
/** Text can be read on all of these: black everywhere, or white. */
const areAlike = (colors: string[]) =>
  ["#000000", "#ffffff"].some((text) => colors.every((color) => contrast(text, color) >= 4.5));

/** A colour of a background, as it is or by the name it has in the theme. */
export const colorIn = (color: string | undefined, palette: Palette) =>
  color?.startsWith("#") ? color : color && palette[color];

/** This colour under what covers a background: how much darker it is, and its tint. */
export function covered(color: string, { dim, tint }: ScreenBackground, palette: Palette): string {
  const dimmed = mix(color, "#000000", (within(dim, 0, 100) ?? 0) / 100);
  const over = colorIn(tint?.color, palette);
  return over && HEX.test(over) ? mix(dimmed, over, (within(tint?.by, 0, 100) ?? 0) / 100) : dimmed;
}

/** Everything that can be behind a card. A picture that nobody has looked at can have any colour. */
function rangeOf(back: ScreenBackground | undefined, whole: Whole, tones?: Tones) {
  const given = back?.gradient ? [back.gradient.from, back.gradient.to] : [back?.color];
  const colors = given
    .map((color) => colorIn(color, whole.palette))
    .filter((color): color is string => color !== undefined && HEX.test(color));
  const under = colors.length > 0 ? colors : behindCards(whole);
  if (!back) return { all: under, middle: under };
  const over = (color: string) => covered(color, back, whole.palette);
  if (!back.picture) return { all: under.map(over), middle: under.map(over) };
  const seen = tones ? [tones.dark, tones.light] : ["#000000", "#ffffff"];
  const isUnderSeen = back.fit === "contain" || tones?.isClear;
  return {
    all: [...seen, ...(isUnderSeen ? under : [])].map(over),
    middle: tones ? [over(tones.all)] : under,
  };
}

/** The colours the cards stand on. Where no text can be read on all of a picture, it is what the picture is on the whole. */
export function groundOf(back: ScreenBackground | undefined, whole: Whole, tones?: Tones): string[] {
  const { all, middle } = rangeOf(back, whole, tones);
  return !back?.picture || areAlike(all) ? all : middle;
}

/** Whether the text of a card that is `solid` per cent solid can be read wherever it stands. What nobody knows counts as any colour. */
export function canBeRead(back: ScreenBackground | undefined, whole: Whole, tones: Tones | undefined, solid: number) {
  const { palette, styles } = whole;
  const card = (ground: string[]) => behind(styles.get("card")?.box?.fill, ground, palette);
  const { all } = rangeOf(back, whole, tones);
  const ground = groundOf(back, whole, tones);
  // As sheet.ts has it.
  const text = readOnAll(palette, [...ground, ...(solid > 0 ? card(ground) : [])], 4.5).text ?? palette.text;
  return all.every((one) => card([one]).every((on) => contrast(text, mix(one, on, solid / 100)) >= 4.5));
}

/** What a text stands on where so much of a picture is seen over these colours, from 0 to 1. */
export function through(under: string[], tones: Tones | undefined, share: number): string[] {
  const seen = tones ? [tones.dark, tones.light] : ["#000000", "#ffffff"];
  const all = under.flatMap((on) => seen.map((one) => mix(on, one, share)));
  return [...new Set(tones?.isClear === false ? all : [...all, ...under])];
}

/** How much less of a picture is seen with each step, until the text can be read. */
const LESS = 0.02;
/** How much of a picture can be seen over these colours, up to `wanted`, so that these texts can still be read on all of it. */
export function readableShare(texts: string[], under: string[], tones: Tones | undefined, wanted: number): number {
  const least = (text: string, on: string[]) => Math.min(...on.map((one) => contrast(text, one)));
  // Where the theme itself has less, a picture takes nothing more.
  const needs = texts.map((text) => ({ text, need: Math.min(4.5, least(text, under)) }));
  const canBeRead = (on: string[]) => needs.every(({ text, need }) => least(text, on) >= need);
  let share = wanted;
  while (share > 0 && !canBeRead(through(under, tones, share))) share = Math.max(share - LESS, 0);
  return share;
}

/** The same for a card with a picture of its own on it, of which it covers so many per cent. */
export function canBeReadOver({ palette, styles, ...whole }: Whole, tones: Tones | undefined, covered: number) {
  const card = behind(styles.get("card")?.box?.fill, behindCards({ palette, styles, ...whole }), palette);
  const text = readOnAll(palette, card, 4.5).text ?? palette.text;
  const seen = tones ? [tones.dark, tones.light] : ["#000000", "#ffffff"];
  return seen.every((one) => card.every((on) => contrast(text, mix(one, on, covered / 100)) >= 4.5));
}
