// Colours and fills as CSS. Everything is made of checked numbers and names: nothing of a theme is ever put into a sheet as it was written.
import type {
  Color,
  DrawingFill,
  Fill,
  FillLayer,
  Gradient,
  GradientStop,
  ImageFill,
  Pattern,
} from "../../formats/types";
import { own } from "../own";
import { luminance, mix, type Palette, READ } from "./colors";

/** The colours of the level of what is drawn. engine.css sets it, by the state of the value. */
const LEVEL = "level";
/** Roles have three forms: as the theme has them (own), and moved to be read where they stand, as text or as a shape. */
export type Form = "own" | "text" | "shape";

/** A name that can stand in a sheet. */
export const isRole = (name: string) => /^[a-z][a-z0-9-]*$/.test(name);

/** A number within what the format allows, or undefined when it is none. */
export const within = (value: unknown, low: number, high: number): number | undefined =>
  typeof value === "number" && Number.isFinite(value) ? Math.min(Math.max(value, low), high) : undefined;

function role(name: string, form: Form, palette: Palette): string | undefined {
  if (name === LEVEL) return "var(--shape-level)";
  return isRole(name) && Object.hasOwn(palette, name)
    ? `var(--${READ.includes(name) ? form : "own"}-${name})`
    : undefined;
}

const parted = (color: Color): [name: string, share: number] | undefined => {
  const [, name, share] = /^([^/]+)(?:\/(\d{1,3}))?$/.exec(color) ?? [];
  return name === undefined || Number(share ?? 0) > 100 ? undefined : [name, Number(share ?? 100)];
};

/** accent, accent/40 or #rrggbb, as CSS. Undefined when it is none of them. */
export function paint(color: unknown, form: Form, palette: Palette): string | undefined {
  if (typeof color !== "string") return undefined;
  if (/^#[0-9a-f]{6}$/i.test(color)) return color;
  const [name, share] = parted(color) ?? [];
  const found = name === undefined ? undefined : role(name, form, palette);
  return !found || share === 100 ? found : `color-mix(in srgb, ${found} ${share}%, transparent)`;
}

/** What a colour looks like on another one. */
function over(color: Color, under: string, palette: Palette): string {
  const [name, share] = color.startsWith("#") ? [color, 100] : (parted(color) ?? ["", 0]);
  const found = name.startsWith("#") ? name : own(palette, name === LEVEL ? "lit" : name);
  return found ? mix(under, found, share / 100) : under;
}

const isStop = (stop: Color | GradientStop): stop is GradientStop => typeof stop === "object" && stop !== null;
const colorsOf = ({ gradient }: Gradient) => gradient.map((stop) => (isStop(stop) ? stop.color : stop));

const RADIAL = /^(circle|ellipse)?( (closest|farthest)-(side|corner))?( at [a-z0-9.%-]+( [a-z0-9.%-]+)?)?$/;

type Painter = (color: Color) => string | undefined;

function gradient(layer: Gradient, painted: Painter): string | undefined {
  const { angle = 180, radial } = layer;
  if (!Array.isArray(layer.gradient)) return undefined;
  const stops = layer.gradient.map((stop) => {
    const color = painted(isStop(stop) ? stop.color : stop);
    if (!isStop(stop)) return color;
    const at = within(stop.at, 0, 100);
    return color && at !== undefined ? `${color} ${at}%` : undefined;
  });
  if (stops.length < 2 || stops.includes(undefined)) return undefined;
  if (radial !== undefined)
    return typeof radial === "string" && RADIAL.test(radial)
      ? `radial-gradient(${radial.trim()}, ${stops.join(", ")})`
      : undefined;
  const turned = within(angle, -360, 360);
  return turned === undefined ? undefined : `linear-gradient(${turned}deg, ${stops.join(", ")})`;
}

/** A picture for a background: how large it is, and where. One with a place is there once, when it isn't said to be a tile. */
export type Image = [image: string, size: string, at?: string, isTile?: boolean];
/** The nine places of a box, as a background has them. */
const PLACES: Record<string, string> = {
  tl: "0 0",
  t: "50% 0",
  tr: "100% 0",
  l: "0 50%",
  c: "50% 50%",
  r: "100% 50%",
  bl: "0 100%",
  b: "50% 100%",
  br: "100% 100%",
};

/** A pattern as pictures for a background, each with the size of its tile. */
function pattern(layer: Pattern, painted: Painter): Image[] | undefined {
  const [color, size] = [painted(layer.color), within(layer.size ?? 8, 1, 400)];
  const width = within(layer.width ?? 1, 0, Math.min(size ?? 0, 100));
  if (!color || size === undefined || width === undefined) return undefined;
  const stripes = (angle: number): Image[] => [
    [
      `repeating-linear-gradient(${angle}deg, transparent 0 ${size - width}px, ${color} ${size - width}px ${size}px)`,
      "auto",
    ],
  ];
  const tile = `${size}px ${size}px`;
  const edge = (angle: number): Image => [
    `linear-gradient(${angle}deg, ${color} ${width}px, transparent ${width}px)`,
    tile,
  ];
  const all: Record<Pattern["pattern"], () => Image[]> = {
    hatch: () => stripes(135),
    lines: () => stripes(180),
    columns: () => stripes(90),
    grid: () => [edge(180), edge(90)],
    dots: () => [[`radial-gradient(circle, ${color} ${width}px, transparent ${width + 0.5}px)`, tile]],
    checks: () => [
      [`conic-gradient(${color} 25%, transparent 0 50%, ${color} 0 75%, transparent 0)`, `${size * 2}px ${size * 2}px`],
    ],
  };
  return own(all, layer.pattern)?.();
}

/** The pictures and the drawings of a theme as CSS. Undefined for one that isn't there. */
export type Pictures = (layer: ImageFill | DrawingFill) => string | undefined;

/** A picture as a layer: once over all of the box, or as a tile that wide. */
function picture(layer: ImageFill | DrawingFill, pictures: Pictures | undefined): Image[] | undefined {
  const { size = "drawing" in layer ? "auto" : "cover" } = layer;
  const wide = typeof size === "string" ? size : within(size, 4, 4000);
  if (wide === undefined || (typeof wide === "string" && !["cover", "contain", "auto"].includes(wide)))
    return undefined;
  const at = layer.at === undefined ? undefined : own(PLACES, layer.at);
  if (layer.at !== undefined && !at) return undefined;
  const image = pictures?.(layer);
  if (!image) return [];
  if (wide === "cover" || wide === "contain") return [[image, wide, at ?? "center"]];
  return [[image, wide === "auto" ? wide : `${wide}px auto`, at, true]];
}

export interface Painted {
  color: string;
  /** The top one first. */
  images: Image[];
}

const layersOf = (fill: Fill): FillLayer[] => (fill === null ? [] : ([fill].flat() as FillLayer[]));

/**
 * A fill as CSS. Undefined when something in it is none. `solid` is put round each of its colours. A picture that isn't there is left out,
 * and what is under it is seen.
 */
export function filling(
  fill: Fill,
  form: Form,
  palette: Palette,
  { solid = (color) => color, pictures }: { solid?: (color: string) => string; pictures?: Pictures } = {},
): Painted | undefined {
  const painted: Painter = (color) => {
    const found = paint(color, form, palette);
    return found && solid(found);
  };
  const [layers, images]: [FillLayer[], Painted["images"]] = [layersOf(fill), []];
  let color = "transparent";
  for (const [i, layer] of layers.entries()) {
    if (typeof layer === "string") {
      const found = painted(layer);
      if (!found) return undefined;
      if (i === layers.length - 1) color = found;
      else images.push([`linear-gradient(${found}, ${found})`, "auto"]);
    } else if (typeof layer !== "object" || layer === null) return undefined;
    else if ("gradient" in layer) {
      const image = gradient(layer, painted);
      if (!image) return undefined;
      images.push([image, "auto"]);
    } else if ("pattern" in layer) {
      const all = pattern(layer, painted);
      if (!all) return undefined;
      images.push(...all);
    } else if ("image" in layer || "drawing" in layer) {
      const all = picture(layer, pictures);
      if (!all) return undefined;
      images.push(...all);
    } else return undefined;
  }
  return { color, images };
}

/** The properties of a background that is filled so. */
export function backgroundRules({ color, images }: Painted): Record<string, string> {
  const rules: Record<string, string> = {
    "background-color": color,
    "background-image": images.map(([image]) => image).join(", ") || "none",
  };
  if (images.length === 0) return rules;
  const each = (of: (image: Image) => string) => images.map(of).join(", ");
  rules["background-size"] = each(([, size]) => size);
  rules["background-repeat"] = each(([, , at, isTile]) => (at && !isTile ? "no-repeat" : "repeat"));
  rules["background-position"] = each(([, , at]) => at ?? "0 0");
  return rules;
}

/** Where a picture lies that is cut off. */
export const middleOf = (middle: [number, number] | undefined) =>
  middle ? middle.map((at) => `${within(at, 0, 100) ?? 50}%`).join(" ") : "center";

/** The same for a bar that stands: what goes along one that lies goes up in it. */
export function uprighted(fill: Fill | undefined): Fill | undefined {
  const isTurned = (layer: FillLayer): layer is Gradient =>
    typeof layer === "object" && layer !== null && "gradient" in layer && layer.radial === undefined;
  const layers = fill ? layersOf(fill) : [];
  if (!layers.some(isTurned)) return undefined;
  const turned = (angle: unknown) => (typeof angle === "number" ? (angle - 90) % 360 : 90);
  return layers.map((one) => (isTurned(one) ? { ...one, angle: turned(one.angle) } : one)) as Fill;
}

/** The one colour that says most of a fill: the lowest plain one. */
export const plainOf = (fill: Fill | undefined): Color | undefined => {
  const layers = fill === undefined ? [] : layersOf(fill);
  const plain = layers.filter((layer): layer is Color => typeof layer === "string").at(-1);
  if (plain) return plain;
  const [first] = layers.filter((layer): layer is Gradient => typeof layer === "object" && "gradient" in layer);
  return first && colorsOf(first)[0];
};

/** The darkest and the lightest of them: what can be read on both can be read on the others. */
function ends(colors: string[]): string[] {
  const sorted = [...new Set(colors)].sort((a, b) => luminance(a) - luminance(b));
  return sorted.length > 2 ? [sorted[0], sorted[sorted.length - 1]] : sorted;
}

/** The colours a fill has on these. A pattern is too thin to count, and of a picture nobody knows. */
export function behind(fill: Fill | undefined, under: string[], palette: Palette): string[] {
  let now = under;
  for (const layer of fill === undefined ? [] : layersOf(fill).toReversed()) {
    const colors =
      typeof layer === "string" ? [layer] : typeof layer === "object" && "gradient" in layer ? colorsOf(layer) : [];
    if (colors.length > 0) now = ends(now.flatMap((one) => colors.map((color) => over(color, one, palette))));
  }
  return now;
}
