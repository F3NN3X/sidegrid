// What a spectrum is coloured in: one fill for all of it, or a colour for each step of how loud it is.
import type { ElementStyles, SoundColoring, SoundStyle } from "../../../formats/types";
import type { Palette } from "../../theme/colors";
import { endsOf, isGradient, stopsOf } from "../../theme/gradient";
import { paint } from "../../theme/paint";

export interface Tones {
  /** Of all that is lit. */
  lit: string | CanvasGradient;
  /** From silent to loud, where each bar has the colour of how high it is. */
  steps?: string[];
  off: string;
  /** Of the marks, when they have one of their own. */
  mark?: string;
  /** Of the light round it. */
  glow: string;
}

/** Those of 1.x, from silent to loud. */
export const RAMPS: Partial<Record<SoundColoring, string[]>> = {
  thermal: ["#1e3a8a", "#0ea5e9", "#22c55e", "#facc15", "#f97316", "#ef4444"],
  viridis: ["#440154", "#3b528b", "#21918c", "#5ec962", "#fde725"],
  magma: ["#000004", "#3b0f70", "#8c2981", "#de4968", "#fe9f6d", "#fcfdbf"],
  ice: ["#0b1020", "#1e3a5f", "#2f7fb5", "#7dd3fc", "#f0f9ff"],
  synth: ["#12062a", "#6b1ea8", "#ff4fd8", "#ff9e5e", "#ffe66d"],
  mono: ["#18181b", "#52525b", "#a1a1aa", "#fafafa"],
};
/** The three colours of a gradient. A card can say others for them. */
const OWN = ["lit", "series-2", "series-3"];
/** Good for the most of it, as on a meter. */
const LEVELS = ["ok", "ok", "ok", "warning", "danger"];

const STEPS = 32;
/** The colour for a level from 0 to 1. */
export const toneOf = (steps: string[], level: number) => steps[Math.round(Math.min(Math.max(level, 0), 1) * STEPS)];

/** Those whose bars have a colour each. In the others the colours lie still, and what is louder reaches further into them. */
const SINGLE = new Set<SoundStyle>(["bars", "mirror", "scroll", "radial"]);
/** Those that grow both ways from the middle. */
const HALVED = new Set<SoundStyle>(["mirror", "wave"]);
const AROUND = new Set<SoundStyle>(["radial", "blob"]);

export type Stops = [color: string, at: number][];
export const spread = (colors: string[]): Stops => colors.map((color, i) => [color, i / (colors.length - 1)]);

/** A strip with these colours, read again at each step: a canvas mixes them as it does in a gradient. */
export function stepsOf(stops: Stops): string[] {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [STEPS + 1, 1];
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) return Array.from({ length: STEPS + 1 }, () => stops[0][0]);
  const strip = context.createLinearGradient(0.5, 0, STEPS + 0.5, 0);
  for (const [color, at] of stops) strip.addColorStop(at, color);
  context.fillStyle = strip;
  context.fillRect(0, 0, STEPS + 1, 1);
  const { data } = context.getImageData(0, 0, STEPS + 1, 1);
  return Array.from({ length: STEPS + 1 }, (_, i) => `rgb(${data.slice(i * 4, i * 4 + 3).join(" ")})`);
}

interface Asked {
  theme: NonNullable<ElementStyles["spectrum"]>;
  palette: Palette;
  style: SoundStyle;
  coloring?: SoundColoring;
  marks?: string;
  /** Of what is drawn, with the pitches from left to right and the foot below. */
  size: [width: number, height: number];
}

/** The colours as they are now. It asks for styles, so it is done once for a theme and a size. */
export function tonesOf(canvas: HTMLCanvasElement, context: CanvasRenderingContext2D, asked: Asked): Tones {
  const { theme, palette, style, coloring, marks, size } = asked;
  const [width, height] = size;
  const { color, caretColor: off } = getComputedStyle(canvas);
  /** A canvas knows no colour by its name, so each is asked for. */
  const seen = (css: string | undefined) => {
    if (!css) return undefined;
    canvas.style.setProperty("color", css);
    const found = getComputedStyle(canvas).color;
    canvas.style.removeProperty("color");
    return found;
  };
  const role = (name: string) => seen(paint(name, "shape", palette));
  const roles = (names: string[]) => names.map((name) => role(name) ?? color);
  const filled = (made: CanvasGradient, stops: Stops) => {
    for (const [one, at] of stops) made.addColorStop(at, one);
    return made;
  };
  const upward = (stops: Stops) => {
    const made = context.createLinearGradient(0, height, 0, 0);
    if (!HALVED.has(style)) return filled(made, stops);
    const both = stops.flatMap(
      ([one, at]): Stops => [
        [one, 0.5 - at / 2],
        [one, 0.5 + at / 2],
      ],
    );
    return filled(made, both);
  };
  const round = (stops: Stops) => {
    const reach = (AROUND.has(style) ? Math.min(width, height) : Math.max(width, height)) / 2;
    return filled(context.createRadialGradient(width / 2, height / 2, 0, width / 2, height / 2, reach), stops);
  };
  const of = { off, mark: marks === undefined ? undefined : role(marks) };

  if (coloring === undefined) {
    const stops = isGradient(theme.color) ? stopsOf(theme.color, "shape", palette) : undefined;
    if (!isGradient(theme.color) || !stops) return { ...of, lit: color, glow: color };
    const lit = context.createLinearGradient(...endsOf(theme.color, width, height));
    return {
      ...of,
      glow: color,
      lit: filled(
        lit,
        stops.map(([one, at]) => [seen(one) ?? color, at]),
      ),
    };
  }
  const own = role("lit") ?? color;
  if (coloring === "one") return { ...of, lit: own, glow: own };
  if (coloring === "across")
    return { ...of, lit: filled(context.createLinearGradient(0, 0, width, 0), spread(roles(OWN))), glow: own };
  if (coloring === "up") return { ...of, lit: upward(spread(roles(OWN))), glow: own };
  if (coloring === "round") return { ...of, lit: round(spread(roles(OWN))), glow: own };
  const stops = spread(RAMPS[coloring] ?? roles(coloring === "levels" ? LEVELS : OWN));
  const steps = stepsOf(stops);
  const glow = toneOf(steps, 0.7);
  if (SINGLE.has(style)) return { ...of, lit: glow, steps, glow };
  return { ...of, lit: style === "blob" ? round(stops) : upward(stops), glow };
}
