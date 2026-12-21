// A theme as one style sheet for the whole stage, and a small theme for the cards that differ from it. Selectors are only ever made of the
// words of the format, and every value goes in as one property.
import type { Box, Card, Style } from "../../formats/types";
import { boxRules, type Rules } from "./box";
import { type Palette, READ, readOnAll, resolve } from "./colors";
import { behind, filling, isRole, paint, within } from "./paint";
import { type Families, familyOf, textRules } from "./text";
import { behindCards, QUIET, recolored, STATES, type Whole, WIDENS } from "./whole";

/** Parts that hold text of other parts: what a theme says of the text in them holds for that. */
const HOLDERS = new Set(["card", "heading", "row", "row-head", "tile", "button", "toggle", "tab", "alert", "island"]);
/** What of it goes on to the text inside. */
const REACH = ["fill", "weight", "shadow", "glow", "underline"];
/** Parts whose fill is what they are, and not what something stands on. */
const NO_GROUND = new Set("bar bar-fill divider rule lamp spectrum heat screen cover fader toggle".split(" "));
/** These have a look of their own wherever they stand. */
const INSIDE = ':is([data-part], [data-room]):not([data-part="chip"], [data-part="digit"], [data-part="ghost"])';

/** The order in which the rules stand. Each wins over those before it. */
const [BASE, WHERE, REACHED, LOUD, WITHIN] = [0, 1, 2, 3, 4];
interface Rule {
  order: number;
  /** Among those of the same order: more states go last, and of the same number the more pressing one. */
  rank?: number;
  selector: string;
  rules: Rules;
}

const partIs = (part: string) => `[data-part="${part}"]`;
const said = (states: string[]) => states.map((state) => `[data-state~="${state}"]`).join("");
const sized = (...sizes: string[]) => `:is(${sizes.map((size) => `[data-size="${size}"]`).join(", ")})`;
/** Parts of a figure. What its value means is written on the number, and the others follow that. */
const FIGURE: Record<string, (states: string) => string> = {
  // Behind it stands the widest it can become, which is as large as it.
  number: (states) => (states ? partIs("number") + states : `:is(${partIs("number")}, [data-room="number"])`),
  unit: (states) => (states ? `${partIs("number")}${states} ~ ` : "") + partIs("unit"),
  decimals: (states) => (states ? `${partIs("number")}${states} ` : "") + partIs("decimals"),
};

/** Where a style counts, inside a card. Undefined when nothing that is drawn can have that state. */
function places(part: string, states: string[], host: string | undefined): string[] | undefined {
  if (states.includes("icon")) return undefined;
  const loud = said(states.filter((state) => !QUIET.has(state) || state === "normal").filter((s) => s !== "pressed"));
  const me = `${states.includes("odd") ? ":nth-child(even of .item)" : ""}${states.includes("pressed") ? ":active" : ""}`;
  if (part === "screen") return host || states.length > 0 ? undefined : [partIs(part)];
  if (part === "card") return [partIs(part) + (host ?? "") + loud];
  const inside = (node: string) => (host ? `${partIs("card")}${host} ${node}` : node);
  const isFigure = Object.hasOwn(FIGURE, part);
  let node = (isFigure ? FIGURE[part](loud) : partIs(part) + loud) + me;
  if (part === "icon" && loud) node = `.symbol${loud} ${partIs(part)}`;
  if (states.includes("dial")) node = `.gauge ${node}`;
  if (states.includes("big")) node = isFigure ? `.number${sized("XL", "XXL")} ${node}` : node + sized("L", "XL", "XXL");
  const all = [inside(node)];
  // The line at the top of a card says how the card is.
  if (part === "heading" && loud) all.push(`${partIs("card")}${host ?? ""}${loud} ${partIs(part)}${me}`);
  return all;
}

/** The colours that can be read on these backgrounds, for everything that stands there. */
function readable(palette: Palette, backgrounds: string[]): Rules {
  const [text, shape] = [readOnAll(palette, backgrounds, 4.5), readOnAll(palette, backgrounds, 3)];
  return Object.fromEntries(
    READ.flatMap((name) => [
      [`--text-${name}`, text[name] ?? palette[name]],
      [`--shape-${name}`, shape[name] ?? palette[name]],
    ]),
  );
}

/** The styles of one part in all the states of `key`, the plainest first. */
function merged(styles: Whole["styles"], key: string): { box: Box; text: NonNullable<Style["text"]> } {
  const [part, ...states] = key.split(":");
  const under = [part, ...states.map((state) => `${part}:${state}`), ...(states.length > 1 ? [key] : [])];
  const all = under.map((name) => styles.get(name));
  return {
    box: Object.assign({}, ...all.map((one) => one?.box)),
    text: Object.assign({}, ...all.map((one) => one?.text)),
  };
}

/** What a card has that differs from the theme's. */
export type Own = Pick<Card, "colors" | "opacity" | "surface">;

interface Sheet {
  whole: Whole;
  palette: Palette;
  families: Families;
  /** What the cards stand on. */
  ground: string[];
  /** The number of the cards it is for, with how they differ. All of the stage without it. */
  card?: { id: number; own: Own };
}

/** The look of a card's own box, when the user wants less of it. */
function surfaced(style: Style, surface: Own["surface"]): Style {
  if (surface !== "plain" && surface !== "none") return style;
  const none: Box = { line: null, ...(surface === "none" && { fill: null, shadow: null, glow: null, glass: 0 }) };
  const less = (box: Box): Box =>
    Object.fromEntries(Object.entries(box).filter(([field]) => field !== "decor" && !Object.hasOwn(none, field)));
  // Its variants have less of the same.
  const vary = style.vary?.map(less) as Style["vary"];
  return { ...style, box: { ...less(style.box ?? {}), ...none }, vary };
}

function* rulesOf({ whole, palette, families, ground, card }: Sheet): Generator<Rule> {
  const host = card && `[data-dress="${card.id}"]`;
  const styles = new Map(whole.styles);
  for (const [key, style] of styles) if (/^card\b/.test(key)) styles.set(key, surfaced(style, card?.own.surface));
  const { opacity } = card?.own ?? {};
  // A card that is less solid shows some of what is behind it.
  const share = (backgrounds: string[]) =>
    opacity === undefined ? backgrounds : [...new Set([...ground, ...(opacity > 0 ? backgrounds : [])])];
  const under = share(behind(styles.get("card")?.box?.fill, ground, palette));

  for (const [key, style] of styles) {
    const [part, ...states] = key.split(":");
    const selectors = places(part, states, host);
    if (!selectors) continue;
    const { box, text } = merged(styles, key);
    const [isCard, isQuiet] = [part === "card", states.every((state) => QUIET.has(state))];
    const rank = states.length * STATES.length + Math.max(0, ...states.map((state) => STATES.indexOf(state)));
    const fields = Object.keys(style.box ?? {});
    // What a value means moves nothing, so its text stays as wide as it is.
    const written = Object.keys(style.text ?? {}).filter((field) => isQuiet || !WIDENS.has(field));
    const isIcon = part === "icon";
    const isPlain = isIcon || Boolean(box.fill);
    const given = { form: isIcon ? "shape" : "text", palette, families, part, isPlain } as const;
    const isGround = fields.includes("fill") && !NO_GROUND.has(part);
    const back = isCard ? share(behind(box.fill, ground, palette)) : behind(box.fill, under, palette);
    yield {
      order: states.length === 0 ? BASE : isQuiet ? WHERE : LOUD,
      rank,
      selector: selectors.join(", "),
      rules: {
        ...boxRules(box, fields, palette, isCard),
        ...textRules(text, written, given),
        ...(isGround ? readable(palette, back) : undefined),
      },
    };
    const reach = written.filter((field) => REACH.includes(field));
    // What a card says of its text is what the parts on it begin with, and not what they are.
    if (!HOLDERS.has(part) || reach.length === 0 || (isCard && isQuiet)) continue;
    yield {
      order: isQuiet ? REACHED : WITHIN,
      rank,
      selector: selectors.map((one) => `${one} ${INSIDE}`).join(", "),
      rules: textRules(text, reach, { ...given, isPlain: true }),
    };
  }
  yield* dealt(styles, palette, host);
}

/** The variants of the card. Which one a card has is on it: see stage.tsx. */
function* dealt(styles: Whole["styles"], palette: Palette, host = ""): Generator<Rule> {
  const { vary, box } = styles.get("card") ?? {};
  if (!vary) return;
  for (const [i, own] of vary.entries())
    yield {
      order: WHERE,
      selector: `${partIs("card")}${host}[data-vary="${i}"]`,
      rules: boxRules({ ...box, ...own }, Object.keys(own), palette, true),
    };
}

/** How the elements are drawn that a theme only chooses something of. */
function* elementRules({ whole, palette, families }: Sheet): Generator<Rule> {
  const { trend, heading } = whole.elements;
  const fill = trend?.style === "line" ? 0 : (within(trend?.fill ?? 14, 0, 100) ?? 14);
  const [wide, line] = [within(trend?.width, 0.5, 8) ?? 2, within(whole.icons.width, 0.5, 4) ?? 2];
  yield { order: BASE, selector: ".trend .line", rules: { "stroke-width": String(wide) } };
  yield { order: BASE, selector: ".trend .area", rules: { opacity: String(fill / 100) } };
  yield { order: BASE, selector: partIs("icon"), rules: { "stroke-width": String(line) } };
  // Fonts of the same size aren't equally large: letters are made as high as those of the usual one, and so are digits.
  if (families.size > 0) {
    yield { order: BASE, selector: ".body", rules: { "font-size-adjust": "0.5" } };
    yield { order: BASE, selector: ".number", rules: { "font-size-adjust": "cap-height 0.7" } };
  }
  const color = trend?.color && paint(trend.color, "shape", palette);
  if (color)
    yield {
      order: BASE,
      selector: '.trend .lines:not([data-role="warning"], [data-role="danger"], [data-role^="series"])',
      rules: { "--shape-level": color },
    };
  if (heading?.icon === false)
    yield { order: BASE, selector: `${partIs("heading")} > ${partIs("icon")}`, rules: { display: "none" } };
}

/** What the stage has itself, or a card with a palette of its own. */
function rootRules({ whole, palette, families, ground, card }: Sheet): Rules {
  const rules: Rules = Object.fromEntries(
    Object.entries(palette).flatMap(([name, color]) => (isRole(name) ? [[`--own-${name}`, color]] : [])),
  );
  Object.assign(rules, readable(palette, behind(whole.styles.get("card")?.box?.fill, ground, palette)));
  rules.color = "var(--text-text)";
  if (card) {
    const solid = within(card.own.opacity, 0, 100);
    return solid === undefined ? rules : { ...rules, "--solid": `${solid}%` };
  }
  const fill = filling(whole.background.fill, "own", palette);
  if (fill) {
    rules["background-color"] = fill.color;
    rules["background-image"] = fill.images.map(([image]) => image).join(", ") || "none";
    if (fill.images.length > 0) rules["background-size"] = fill.images.map(([, size]) => size).join(", ");
  }
  const body = familyOf("body", families);
  if (body) rules["font-family"] = body;
  return rules;
}

/** What of a sheet decides how much room something takes. */
const TAKES_ROOM = new Set([
  "font-family",
  "font-size",
  "font-size-adjust",
  "font-style",
  "font-weight",
  "letter-spacing",
  "text-transform",
  "padding",
  "display",
  "--scale",
]);

function made(sheet: Sheet): { sheet: CSSStyleSheet; shape: string } {
  const root = sheet.card ? ".stage.stage.stage" : ".stage.stage";
  const all = [...rulesOf(sheet), ...(sheet.card ? [] : elementRules(sheet))];
  all.sort((a, b) => a.order - b.order || (a.rank ?? 0) - (b.rank ?? 0));
  const to = new CSSStyleSheet();
  const shape: unknown[] = [];
  const put = (selector: string, rules: Rules) => {
    const entries = Object.entries(rules);
    if (entries.length === 0) return;
    const { style } = to.cssRules[to.insertRule(`${selector} {}`, to.cssRules.length)] as CSSStyleRule;
    for (const [name, value] of entries) style.setProperty(name, value);
    const sizes = entries.filter(([name]) => TAKES_ROOM.has(name));
    if (sizes.length > 0) shape.push([selector, sizes]);
  };
  const first = sheet.card ? `${root} :where(${partIs("card")}[data-dress="${sheet.card.id}"])` : root;
  put(first, rootRules(sheet));
  for (const { selector, rules } of all) put(`${root} :where(${selector})`, rules);
  return { sheet: to, shape: JSON.stringify(shape) };
}

/** The sheet of a stage; and what of it decides the size of a card, so that another palette finds none again. */
export const themeSheet = (whole: Whole, families: Families) =>
  made({ whole, palette: whole.palette, families, ground: behindCards(whole) });

/** The most cards with something of their own that are kept, for who tries one colour after another. */
const MOST = 60;
type Dressed = {
  id: number;
  sheet: CSSStyleSheet;
  /** Its colours that are none here. */
  lost: string[];
};
const kept = new WeakMap<Whole, Map<string, Dressed>>();
let last = 0;

/** The sheet of a card that differs from the others, and the number it is found by. Undefined for one that doesn't. */
export function cardSheet(whole: Whole, families: Families, own: Own): Dressed | undefined {
  const { colors = {}, opacity, surface = "theme" } = own;
  if (Object.keys(colors).length === 0 && opacity === undefined && surface === "theme") return undefined;
  const all = kept.get(whole) ?? new Map<string, Dressed>();
  kept.set(whole, all);
  const key = JSON.stringify([colors, opacity, surface, [...families]]);
  const known = all.get(key);
  if (known) return known;
  const { colors: changed, lost } = recolored(whole.colors, colors);
  const palette = resolve(changed);
  const card = { id: ++last, own };
  const { sheet } = made({ whole, palette, families, ground: behindCards(whole), card });
  if (all.size >= MOST) all.delete(all.keys().next().value as string);
  all.set(key, { id: card.id, sheet, lost });
  return all.get(key);
}
