// A theme as one style sheet for the whole stage. Every value goes in as one property, made of checked numbers and names: nothing of a
// theme is ever put into the text of a sheet.
import type { Box, Color, Colors, Fill, Line, Shadow, Style, TextStyle, Theme } from "../../formats/types";
import { own } from "../own";
import { mix, type Palette, READ, readOn, resolve } from "./colors";

const PARTS = new Set(
  `screen card heading index title rule note icon number decimals unit digit ghost cue lamp avatar spectrum label text chip list row
  row-head time cell bar bar-fill button toggle fader tab divider cover art tile heat trend alert island`.split(/\s+/),
);
const STATES = new Set("normal big dial icon ok info warning danger missing on off current odd pressed".split(" "));
/** Parts that hold text of other parts: their fill decides which colours can be read on them, and their state colours what is in them. */
const HOLDERS = new Set([
  "card",
  "heading",
  "list",
  "row",
  "row-head",
  "tile",
  "chip",
  "button",
  "tab",
  "alert",
  "island",
]);
/** The colours of the level of what is drawn. engine.css sets it, by the state of the value. */
const LEVEL = "level";

/** Roles have three forms: as the theme has them (own), and moved to be read where they stand, as text or as a shape. */
type Form = "own" | "text" | "shape";

function role(name: string, form: Form, palette: Palette): string | undefined {
  if (name === LEVEL) return "var(--shape-level)";
  return Object.hasOwn(palette, name) ? `var(--${READ.includes(name) ? form : "own"}-${name})` : undefined;
}

/** accent, accent/40 or #rrggbb, as CSS. Undefined when it is none of them. */
function paint(color: Color, form: Form, palette: Palette): string | undefined {
  if (/^#[0-9a-f]{6}$/i.test(color)) return color;
  const [name, share] = color.split("/");
  const found = role(name, form, palette);
  if (!found || share === undefined) return found;
  const percent = Number(share);
  return percent >= 0 && percent <= 100 ? `color-mix(in srgb, ${found} ${percent}%, transparent)` : undefined;
}

const px = (value: unknown) => (typeof value === "number" && Number.isFinite(value) ? `${value}px` : undefined);

/** The one colour of a plain fill. Gradients, patterns and pictures are drawn later. */
const plain = (fill: Fill | undefined): Color | undefined => (typeof fill === "string" ? fill : undefined);

function corner(corner: NonNullable<Box["corners"]>): string | undefined {
  const each = [corner].flat().map((one) => {
    if (typeof one === "number") return px(one);
    // Until the other shapes are drawn, each of them is a round corner of the same size.
    const [, size, unit] = /^\w+ (\d+(?:\.\d+)?)(%?)/.exec(one) ?? [];
    return size === undefined ? "0px" : `${size}${unit || "px"}`;
  });
  return each.every((one) => one !== undefined) ? each.join(" ") : undefined;
}

const setAll = (style: CSSStyleDeclaration, values: Record<string, string | undefined>) => {
  for (const [name, value] of Object.entries(values)) if (value !== undefined) style.setProperty(name, value);
};

function shadow(one: Shadow, palette: Palette): string | undefined {
  const color = paint(one.color, "own", palette);
  const sizes = [one.x, one.y, one.blur, one.spread].map((n) => px(n ?? 0));
  if (!color || sizes.includes(undefined)) return undefined;
  return `${one.inside ? "inset " : ""}${sizes.join(" ")} ${color}`;
}

/** A line all round is drawn as a shadow inside the box, so a state that has one moves nothing. */
function line(line: Line | undefined, palette: Palette): string | undefined {
  if (!line) return undefined;
  const { color, width = 1 } = typeof line === "string" ? { color: line } : line;
  const [found, size] = [paint(color, "own", palette), px(width)];
  return found && size && `inset 0 0 0 ${size} ${found}`;
}

function putBox(style: CSSStyleDeclaration, box: Box, palette: Palette) {
  const fill = plain(box.fill);
  const shadows = [box.shadow ?? []].flat().map((one) => shadow(one, palette));
  const edges = [line(box.line, palette), ...shadows].filter((one) => one !== undefined);
  setAll(style, {
    "background-color": box.fill === null ? "transparent" : fill && paint(fill, "own", palette),
    "border-radius": box.corners === undefined ? undefined : corner(box.corners),
    "box-shadow": edges.length > 0 ? edges.join(", ") : undefined,
  });
  const pads = [box.pad ?? []].flat().map(px);
  if (pads.length > 0 && !pads.includes(undefined)) style.setProperty("padding", pads.join(" "));
}

const CASES = { upper: "uppercase", lower: "lowercase", normal: "none" };

function putText(style: CSSStyleDeclaration, text: TextStyle, form: Form, palette: Palette) {
  const fill = plain(text.fill);
  setAll(style, {
    color: fill && paint(fill, form, palette),
    "font-weight": typeof text.weight === "number" ? String(text.weight) : undefined,
    "text-transform": text.case && own(CASES, text.case),
    "letter-spacing": typeof text.spacing === "number" ? `${text.spacing}em` : undefined,
    "font-style": text.slant ? "italic" : undefined,
  });
}

/** Sets the colours that can be read on a background, for everything on it. */
function putReadable(style: CSSStyleDeclaration, palette: Palette, background: string) {
  const [text, shape] = [readOn(palette, background, 4.5), readOn(palette, background, 3)];
  for (const name of READ) {
    style.setProperty(`--text-${name}`, text[name] ?? palette[name]);
    style.setProperty(`--shape-${name}`, shape[name] ?? palette[name]);
  }
}

/** What a fill looks like on a card. */
function over(fill: Color, palette: Palette): string | undefined {
  const [name, share] = fill.split("/");
  const color = name.startsWith("#") ? name : own(palette, name);
  return color && mix(palette.card, color, share === undefined ? 1 : Number(share) / 100);
}

/** A new rule at the end of the sheet. `selector` is only ever made of the words above. */
function rule(sheet: CSSStyleSheet, selector: string): CSSStyleDeclaration {
  const at = sheet.insertRule(`${selector} {}`, sheet.cssRules.length);
  return (sheet.cssRules[at] as CSSStyleRule).style;
}

/** Where the parts are that a sheet is for: anywhere on the stage, or on the cards with this number, which are parts themselves. */
const places = (me: string, card: number | undefined) =>
  card === undefined ? me : `:is([data-colors="${card}"]${me}, [data-colors="${card}"] ${me})`;

function putStyle(sheet: CSSStyleSheet, key: string, style: Style, palette: Palette, card?: number) {
  const [part, ...states] = key.split(":");
  if (!PARTS.has(part) || !states.every((state) => STATES.has(state))) return;
  const me = `[data-part="${part}"]${states.map((state) => `[data-state~="${state}"]`).join("")}`;
  const own = rule(sheet, places(me, card));
  if (style.box) putBox(own, style.box, palette);
  // A card can be less solid than the theme has it.
  const solid = part === "card" && own.getPropertyValue("background-color");
  if (solid) own.setProperty("background-color", `color-mix(in srgb, ${solid} var(--solid, 100%), transparent)`);
  // An icon is a shape, not text.
  if (style.text) putText(own, style.text, part === "icon" ? "shape" : "text", palette);
  if (!HOLDERS.has(part)) return;
  const fill = plain(style.box?.fill);
  const background = fill && over(fill, palette);
  if (background) putReadable(own, palette, background);
  // What a state says of text is so for all of the text in it, but for a chip, which has a box of its own.
  if (style.text && states.length > 0)
    putText(rule(sheet, `${places(me, card)} [data-part]:not([data-part="chip"])`), style.text, "text", palette);
}

/** The colours a theme has with one of its palettes. */
export function paletteOf(theme: Theme, id: string | undefined, own?: Colors): Palette {
  const chosen = theme.palettes?.find((palette) => palette.id === id);
  return resolve({ ...theme.colors, ...chosen?.colors, ...own });
}

/** The sheet of a stage, or of the cards on it with this number. */
export function themeSheet(theme: Theme, palette: Palette, card?: number): CSSStyleSheet {
  const sheet = new CSSStyleSheet();
  const all = rule(sheet, card === undefined ? ".stage" : `[data-colors="${card}"]`);
  for (const [name, color] of Object.entries(palette))
    if (/^[a-z][a-z0-9-]*$/.test(name)) all.setProperty(`--own-${name}`, color);
  putReadable(all, palette, palette.card);
  const fill = card === undefined ? (plain(theme.background?.fill) ?? "screen") : undefined;
  setAll(all, { "background-color": fill && paint(fill, "own", palette), color: "var(--text-text)" });
  for (const [key, style] of Object.entries(theme.styles ?? {})) putStyle(sheet, key, style, palette, card);
  return sheet;
}
