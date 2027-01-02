// A theme as one style sheet for the whole stage, and a small theme for the cards that differ from it. Selectors are only ever made of the
// words of the format, and every value goes in as one property.
import type { Box, Card, CardLook, Style } from "../../formats/types";
import { own } from "../own";
import { boxRules, isDressed, type Painting, type Rules } from "./box";
import { contrast, mix, type Palette, READ, readOnAll, resolve } from "./colors";
import { firstOf, isGradient } from "./gradient";
import { chosenOn, lookedAt, type ShapedLook, shaped, shining, type Written } from "./look";
import { backgroundRules, behind, filling, isRole, type Pictures, paint, uprighted, within } from "./paint";
import { digitOf, type Families, familyOf, textRules } from "./text";
import { behindCards, plainWeight, QUIET, recolored, STATES, type Whole, WIDENS } from "./whole";

/** Parts that hold text of other parts: what a theme says of the text in them holds for that. */
const HOLDERS = new Set([
  "card",
  "heading",
  "row",
  "row-head",
  "tile",
  "block",
  "button",
  "toggle",
  "tab",
  "alert",
  "island",
]);
/** What of it goes on to the text inside. */
const REACH = ["fill", "weight", "shadow", "glow", "underline"];
/** Parts whose fill is what they are, and not what something stands on. */
const NO_GROUND = new Set("bar bar-fill divider rule now lamp spectrum heat screen cover fader toggle".split(" "));
/** These have a look of their own wherever they stand. */
const INSIDE = ':is([data-part], [data-room]):not([data-part="chip"])';

/** The order in which the rules stand. Each wins over those before it. */
const [BASE, WHERE, REACHED, LOUD, WITHIN, ISLAND] = [0, 1, 2, 3, 4, 5];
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
  // Only a key says of itself that it has nothing but an icon.
  const isBare = states.includes("icon");
  if (isBare && part !== "button") return undefined;
  const isSaid = (state: string) => !QUIET.has(state) || state === "normal" || (isBare && state === "icon");
  const loud = said(states.filter(isSaid).filter((s) => s !== "pressed"));
  const me = `${states.includes("odd") ? ":nth-child(even of .item)" : ""}${states.includes("pressed") ? "[data-pressed]:where(:not([data-press]))" : ""}`;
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

const isQuietIn = (states: string[]) => states.every((state) => QUIET.has(state));
/** Where the rule of a part in these states stands among the others. */
const orderOf = (states: string[]) => ({
  order: states.length === 0 ? BASE : isQuietIn(states) ? WHERE : LOUD,
  rank: states.length * STATES.length + Math.max(0, ...states.map((state) => STATES.indexOf(state))),
});
const inOrder = (a: { order: number; rank?: number }, b: { order: number; rank?: number }) =>
  a.order - b.order || (a.rank ?? 0) - (b.rank ?? 0);

/** The filled part of a bar that stands. */
const standing = (selector: string) => `${selector}:is(.bar[data-upright] *, .meter[data-upright] *)`;
/** What such a one has beside its box: a gradient that goes up. */
const upright = (part: string, box: Box | undefined): Box | undefined => {
  const fill = part === "bar-fill" ? uprighted(box?.fill) : undefined;
  return fill ? { fill } : undefined;
};

/** One of the boxes a part can have, and where it has it. */
export interface Boxed {
  selector: string;
  box: Box;
  /** The style it is from. Undefined for a variant. */
  key?: string;
}

/** The boxes of each part that has something to draw which CSS hasn't, in the order in which each adds to those before it. */
export function boxesOf({ styles }: Whole): Map<string, Boxed[]> {
  const all: (Boxed & { part: string; order: number; rank: number })[] = [...styles].flatMap(([key, { box }]) => {
    const [part, ...states] = key.split(":");
    const selectors = box && places(part, states, undefined);
    if (!selectors) return [];
    const [order, up] = [orderOf(states), upright(part, box)];
    const all = [{ part, key, box, selector: selectors.join(", "), ...order }];
    return up ? [...all, { part, key, box: up, selector: selectors.map(standing).join(", "), ...order }] : all;
  });
  for (const [i, box] of (styles.get("card")?.vary ?? []).entries())
    all.push({ part: "card", box, selector: `${partIs("card")}[data-vary="${i}"]`, order: WHERE, rank: 0 });
  const dressed = new Set(all.filter(({ box }) => isDressed(box)).map(({ part }) => part));
  const found = new Map<string, Boxed[]>();
  for (const { part, key, box, selector } of all.sort(inOrder))
    if (dressed.has(part)) found.set(part, [...(found.get(part) ?? []), { selector, box, key }]);
  return found;
}

/** The colours that can be read on these backgrounds, for everything that stands there. */
export function readable(palette: Palette, backgrounds: string[]): Rules {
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

/** How much bolder a line round its letters makes a text, in em for each 100 of its weight. */
const BOLDER = 0.012;
/** What a value means makes no text wider, so a bolder one gets a line round its letters: that takes no room. */
function bolder(weight: unknown, plain: number, { outline }: NonNullable<Style["text"]>): Rules {
  const more = (within(weight, 100, 900) ?? plain) - plain;
  return more > 0 && !outline ? { "-webkit-text-stroke": `${((more / 100) * BOLDER).toFixed(3)}em currentcolor` } : {};
}

/** What a card has that differs from the theme's. */
export type Own = Pick<Card, "colors" | "opacity" | "surface"> & { look?: ShapedLook };

interface Sheet {
  whole: Whole;
  palette: Palette;
  pictures?: Pictures;
  families: Families;
  /** What the cards stand on. */
  ground: string[];
  /** The number of the cards it is for, with how they differ. All of the stage without it. */
  card?: { id: number; own: Own };
}

/** The look of a card's own box, when the user wants less of it. */
export function surfaced(style: Style, surface: Own["surface"]): Style {
  if (surface !== "plain" && surface !== "none") return style;
  const none: Box = { line: null, ...(surface === "none" && { fill: null, shadow: null, glow: null, glass: 0 }) };
  const less = (box: Box): Box =>
    Object.fromEntries(Object.entries(box).filter(([field]) => field !== "decor" && !Object.hasOwn(none, field)));
  // Its variants have less of the same.
  const vary = style.vary?.map(less) as Style["vary"];
  return { ...style, box: { ...less(style.box ?? {}), ...none }, vary };
}

/**
 * What stands on a card that differs from the others like this one has under it: the colours of its surface, on the ground of the page.
 * `state`: while something on it says that.
 */
export function groundOn(
  { colors: raw, styles, palette }: Whole,
  { colors, opacity, surface }: Own,
  ground: string[],
  state?: string,
) {
  const own = colors ? resolve(recolored(raw, colors).colors) : palette;
  const { fill } = merged(styles, state ? `card:${state}` : "card").box;
  const on = behind(surfaced({ box: fill === undefined ? {} : { fill } }, surface).box?.fill, ground, own);
  return seen(on, ground, opacity);
}

/** What a card has under what stands on it: as it is, and in each of its alarms. */
export type Grounds = Record<"card" | "warning" | "danger", string[]>;
export const groundsOn = (whole: Whole, own: Own, ground: string[]): Grounds => ({
  card: groundOn(whole, own, ground),
  warning: groundOn(whole, own, ground, "warning"),
  danger: groundOn(whole, own, ground, "danger"),
});

/** A card that is less solid shows some of what is behind it. */
const seen = (on: string[], ground: string[], opacity: number | undefined) =>
  opacity === undefined ? on : [...new Set([...ground, ...(opacity > 0 ? on : [])])];

/** Whether nothing of what it lies on is seen through it. */
export const isSolid = (fill: Box["fill"], palette: Palette) =>
  behind(fill, ["#000000"], palette).join() === behind(fill, ["#ffffff"], palette).join();

function* rulesOf({ whole, palette, pictures, families, ground, card }: Sheet): Generator<Rule> {
  const host = card && `[data-dress="${card.id}"]`;
  const styles = new Map(whole.styles);
  const { opacity, surface, look } = card?.own ?? {};
  const chosen = chosenOn(whole, look, surface);
  for (const [key, style] of styles)
    if (/^card\b/.test(key)) styles.set(key, shaped(surfaced(style, surface), key, chosen));
  const share = (backgrounds: string[]) => seen(backgrounds, ground, opacity);
  const under = share(behind(styles.get("card")?.box?.fill, ground, palette));

  // On an island what has a solid surface of its own, such as a key, isn't in the colour of the island's text: it can be as light as that.
  // Once for all of them: no card has an island in it.
  const solid = (card ? [] : [...styles]).flatMap(([key, { box }]) => {
    const [part, ...states] = key.split(":");
    if (!box?.fill || NO_GROUND.has(part) || part === "card" || part === "island" || !isSolid(box.fill, palette))
      return [];
    return [{ key, all: places(part, states, host) ?? [] }];
  });
  const apart = solid.flatMap(({ all }) => all.flatMap((one) => [one, `${one} *`])).join(", ");
  for (const { key, all } of solid)
    if (!merged(styles, key).text.fill)
      yield {
        order: BASE,
        selector: all.map((one) => `${partIs("island")} ${one}`).join(", "),
        rules: { color: "var(--text-text)" },
      };

  for (const [key, style] of styles) {
    const [part, ...states] = key.split(":");
    const selectors = places(part, states, host);
    if (!selectors) continue;
    const { box, text } = merged(styles, key);
    const [isCard, isQuiet] = [part === "card", isQuietIn(states)];
    const { order, rank } = orderOf(states);
    const fields = Object.keys(style.box ?? {});
    // What a value means moves nothing, so its text stays as wide as it is.
    const written = Object.keys(style.text ?? {}).filter((field) => isQuiet || !WIDENS.has(field));
    const isIcon = part === "icon";
    const isPlain = isIcon || Boolean(box.fill);
    const given = { form: isIcon ? "shape" : "text", palette, pictures, families, part, isPlain } as const;
    const isGround = fields.includes("fill") && !NO_GROUND.has(part);
    const back = isCard ? share(behind(box.fill, ground, palette)) : behind(box.fill, under, palette);
    const rules: Rules = {
      ...boxRules(box, fields, { palette, pictures, isCard }),
      ...textRules(text, written, given),
      ...(isGround ? readable(palette, back) : undefined),
      // The text on it can be read there, so on a key in the colour of the text its own can.
      ...(isGround && part === "alert" ? { "--ground": back[0] } : undefined),
    };
    // What is seen of a fill that lies still has its corners: see data-reveal in bar.css.
    if (part === "bar-fill" && rules["border-radius"]) rules["--ends"] = rules["border-radius"];
    const bold = isQuiet ? {} : bolder(style.text?.weight, plainWeight(styles, part), text);
    Object.assign(rules, bold);
    yield { order, rank, selector: selectors.join(", "), rules };
    const up = upright(part, style.box);
    if (up)
      yield {
        order,
        rank,
        selector: selectors.map(standing).join(", "),
        rules: boxRules(up, ["fill"], { palette, pictures }),
      };
    const reach = written.filter((field) => REACH.includes(field));
    // What a card says of its text is what the parts on it begin with, and not what they are.
    if (!HOLDERS.has(part) || (reach.length === 0 && Object.keys(bold).length === 0) || (isCard && isQuiet)) continue;
    const reached = (fields: string[], but = "") => ({
      order: isQuiet ? REACHED : WITHIN,
      rank,
      selector: selectors.map((one) => `${one} ${INSIDE}${but}`).join(", "),
      rules: textRules(text, fields, { ...given, isPlain: true }),
    });
    if (part === "island" && apart) {
      yield reached(
        ["fill"].filter((field) => reach.includes(field)),
        `:not(${apart})`,
      );
      yield reached(reach.filter((field) => field !== "fill"));
    } else yield reached(reach);
    if (Object.keys(bold).length > 0) yield { ...reached([]), rules: bold };
  }
  yield* dealt(styles, { palette, pictures, isCard: true }, host);
  if (look?.numberGlow && look.numberGlow !== "none") yield* lights(styles, { palette, under, host: host ?? "" }, look);
}

const ALARMS = ["warning", "danger"];
/** The light round the numbers of a card, and round text as large as those: in its accent, and in an alarm in the colour of that. */
function* lights(
  styles: Whole["styles"],
  { palette, under, host }: { palette: Palette; under: string[]; host: string },
  { numberGlow }: Pick<CardLook, "numberGlow">,
): Generator<Rule> {
  const fillOf = (key: string) => merged(styles, key).box.fill;
  const alarmed = (state: string) => behind(fillOf(`card:${state}`), under, palette);
  const tile = behind(fillOf("tile"), under, palette);
  const onIt = (key: string, grounds: string[], isLax = false): Written[] => {
    const { fill = "text" } = merged(styles, key).text;
    return grounds.flatMap((on) => {
      const read = { ...palette, ...readOnAll(palette, [on], 4.5) };
      return behind(fill as Box["fill"], [on], read).map((color) => ({
        color,
        on,
        isLax: isLax || color === palette.accent,
      }));
    });
  };
  const beside = (grounds: string[]) => ["unit", "decimals"].flatMap((key) => onIt(key, grounds, true));
  const calm = [...under, ...tile, ...ALARMS.flatMap(alarmed)];
  const accent = { light: palette.accent, css: "var(--own-accent)" };
  const value = (number: string) => `${partIs("card")}${host} ${number} > .value`;
  const title = places("title", ["big"], host) ?? [];
  const on = (light: typeof accent, written: Written[]) => shining(numberGlow, light, written);
  const all: [selectors: string[], rules: Rules | undefined][] = [];
  // Each of them can have another colour, and so another light. A value of which nothing is said is one that is lit.
  const forms = [
    ["", ".number"],
    [":big", `.number${sized("XL", "XXL")}`],
    [":dial", ".gauge .number"],
  ];
  for (const [state, means] of [
    ["", ""],
    [":normal", '[data-means="normal"]'],
  ])
    for (const [form, node] of forms) {
      const written = [...onIt(`number${state}${form}`, calm, form === ":big"), ...beside(calm)];
      all.push([[value(node) + means], on(accent, written)]);
    }
  all.push([title, on(accent, onIt("title:big", calm, true))]);
  for (const state of ALARMS) {
    const grounds = [...under, ...tile, ...alarmed(state)];
    const own = { light: palette[state], css: `var(--own-${state})` };
    const isIt = `[data-means="${state}"]`;
    all.push(
      [forms.map(([, node]) => value(node) + isIt), on(own, onIt(`number:${state}`, grounds, true))],
      [title.map((one) => one + said([state])), on(own, onIt(`title:${state}`, grounds, true))],
    );
  }
  for (const [selectors, rules] of all) if (rules) yield { order: BASE, selector: selectors.join(", "), rules };
  // The light of one at the edge goes on a little beside it.
  const over = { overflow: "clip", "overflow-clip-margin": "8px" };
  yield { order: BASE, selector: `${partIs("card")}${host} > .body`, rules: over };
}

/** The variants of the card. Which one a card has is on it: see stage.tsx. */
function* dealt(styles: Whole["styles"], painting: Painting, host = ""): Generator<Rule> {
  const { vary, box } = styles.get("card") ?? {};
  if (!vary) return;
  for (const [i, one] of vary.entries())
    yield {
      order: WHERE,
      selector: `${partIs("card")}${host}[data-vary="${i}"]`,
      rules: boxRules({ ...box, ...one }, Object.keys(one), painting),
    };
}

/** With less contrast than this two colours are hardly another. */
export const LIKE = 1.4;
/** Roles that say something by their colour. */
const LOUDER = /^(accent|lit|on|ok|warning|danger|info|series-\d)$/;
/** How much of its text a bar's track has on an island in the accent. */
const TRACK = 0.3;

/**
 * On an island in the colour of the accent, what has that colour has the one of its text. What stands there on a surface of its own that is
 * another one keeps its colours.
 */
function* onAccent({ whole: { styles }, palette }: Sheet): Generator<Rule> {
  const { accent } = palette;
  const ink = readOnAll(palette, [accent], 4.5).ink ?? palette.ink;
  const like = Object.keys(palette).filter((role) => LOUDER.test(role) && contrast(palette[role], accent) < LIKE);
  const here = { ...palette, ...Object.fromEntries(like.map((role) => [role, ink])), track: mix(accent, ink, TRACK) };
  const forms = (role: string) => (READ.includes(role) ? ["own", "text", "shape"] : ["own"]);
  // The colour of its text can be one that somebody chose: see over/island/look.ts.
  const text = like.flatMap((role) => forms(role).map((form) => [`--${form}-${role}`, "var(--text-ink)"]));
  const island = `${partIs("island")}[data-on="accent"]`;
  const rules = { ...Object.fromEntries(text), "--own-track": here.track, "--shape-level": "var(--shape-lit)" };
  yield { order: ISLAND, selector: `${island} > .in`, rules };
  // The shadow a number has on a card is in the colour of that, which can be the one of its text here.
  yield { order: ISLAND, selector: `${island} ${partIs("number")}`, rules: { "text-shadow": "inherit" } };
  for (const [key, { box: { fill } = {} }] of styles) {
    const [part, ...states] = key.split(":");
    if (!fill || NO_GROUND.has(part) || part === "card" || part === "island" || part === "alert") continue;
    const selectors = places(part, states, undefined);
    if (!selectors) continue;
    const own = behind(fill, [accent], palette);
    const isOther = own.every((back) => contrast(back, accent) >= LIKE);
    const back = isOther ? own : behind(fill, [accent], here);
    const read = readable(isOther ? palette : here, back);
    // The text on it is in the ink too. Where that can't be read, the theme's own text can.
    if (isOther && read["--text-ink"] !== palette.ink) read["--text-ink"] = read["--text-text"];
    const { order, rank } = orderOf(states);
    yield {
      order: ISLAND + order,
      rank,
      selector: selectors.map((one) => `${island} ${one}`).join(", "),
      rules: {
        ...(isOther && Object.fromEntries([...like, "track"].map((role) => [`--own-${role}`, palette[role]]))),
        ...read,
        "--shape-level": "var(--shape-lit)",
      },
    };
  }
}

/**
 * On an island in colours somebody chose, what has a surface of its own is read as the theme's own text is, and not as something quiet.
 * What the theme writes in its ink there, such as a key that is on, stays so.
 */
function* onChosen({ whole: { styles }, palette }: Sheet): Generator<Rule> {
  const island = `${partIs("island")}[data-on="chosen"]`;
  // In a gauge a number's shadow is in the colour of the card, which can be the one of its text here.
  yield { order: ISLAND, selector: `${island} .gauge ${partIs("number")}`, rules: { "text-shadow": "inherit" } };
  for (const [key, { box: { fill } = {} }] of styles) {
    const [part, ...states] = key.split(":");
    if (!fill || NO_GROUND.has(part) || part === "card" || part === "island" || part === "alert") continue;
    const selectors = places(part, states, undefined);
    if (!selectors) continue;
    const { order, rank } = orderOf(states);
    const isInk = merged(styles, key).text.fill === "ink";
    const ink = isInk ? readable(palette, behind(fill, [palette.card], palette))["--text-ink"] : "var(--text-text)";
    const selector = selectors.map((one) => `${island} ${one}`).join(", ");
    yield { order: ISLAND + order, rank, selector, rules: { "--text-ink": ink } };
  }
}

/** The light round the line of a graph: how much wider than the line each part of it is, in px, and how strong the innermost. */
const LIGHT = { soft: [4, 0.14], strong: [5, 0.24] } as const;

/** How graphs, rings and bars are drawn, on the stage or on a card that chose it. */
function* drawnRules({ elements: { trend, rings, bar } }: Whole, host?: string): Generator<Rule> {
  const on = (node: string) => (host ? `${partIs("card")}${host} ${node}` : node);
  const thick = within(bar?.thick, 0.3, 2);
  if (thick) yield { order: BASE, selector: on(".bar"), rules: { "--thick": String(thick) } };
  const ring = within(rings?.thick, 0.3, 2);
  if (ring) yield { order: BASE, selector: on(":is(.rings, .gauge)"), rules: { "--ring": String(ring) } };
  const fill = trend?.style === "line" ? 0 : (within(trend?.fill ?? 14, 0, 100) ?? 14);
  const wide = within(trend?.width, 0.5, 8) ?? 2;
  // What the theme says of its own style isn't there on a card with another one.
  // The chart of a list has its lines, whatever a card chose.
  const line = on(host ? ".trend:not(.chart) .line" : ".trend .line");
  yield { order: BASE, selector: line, rules: { "stroke-width": String(wide) } };
  if (host) yield { order: BASE, selector: line, rules: { "stroke-dasharray": "none", "stroke-linecap": "butt" } };
  const light = own<readonly [number, number]>(LIGHT, trend?.glow ?? "none");
  if (light) {
    const rules = { "--line": String(wide), "--reach": String(light[0]), "--strong": String(light[1]) };
    yield { order: BASE, selector: on(".trend .light"), rules };
  }
  yield { order: BASE, selector: on(".trend .area"), rules: { opacity: String(fill / 100) } };
  // One column in 48, with a little room between them.
  const column = `calc(100cqw / 48 * ${trend?.style === "dots" ? 0.45 : 0.72})`;
  const pitch = within(trend?.pitch, 2, 40) ?? 5;
  const columned: Record<string, Rules> = {
    bars: { "stroke-width": column },
    segments: { "stroke-width": column, "stroke-dasharray": `${pitch * 0.6} ${pitch * 0.4}` },
    dots: { "stroke-width": column, "stroke-linecap": "round", "stroke-dasharray": "0 calc(100cqw / 48)" },
  };
  const columns = own(columned, trend?.style ?? "");
  if (columns) yield { order: BASE, selector: line, rules: columns };
}

/** How the elements are drawn that a theme only chooses something of. */
function* elementRules({ whole, palette, families }: Sheet): Generator<Rule> {
  const { trend, heading, spectrum } = whole.elements;
  yield* drawnRules(whole);
  // A gradient is drawn by the elements themselves: see gradient.ts.
  const [lit, unlit] = [spectrum?.color && firstOf(spectrum.color), spectrum?.off].map(
    (one) => one && paint(one, "shape", palette),
  );
  if (lit || unlit)
    yield {
      order: BASE,
      selector: ".spectrum",
      rules: { ...(lit && { color: lit }), ...(unlit && { "caret-color": unlit }) },
    };
  const line = within(whole.icons.width, 0.5, 4) ?? 2;
  if (trend?.grid && trend.grid !== "none")
    yield {
      order: BASE,
      selector: ".trend .grid",
      rules: { display: "inline", "stroke-dasharray": trend.grid === "dashed" ? "4 5" : "none" },
    };
  if (trend?.lead && trend.lead !== "none") {
    // The end of the line has room for it.
    yield { order: BASE, selector: ".trend .plot > :is(svg, .window)", rules: { width: "calc(100% - 4px)" } };
    yield {
      order: BASE,
      selector: ".trend .lead",
      rules: {
        "stroke-linecap": trend.lead === "dot" ? "round" : "square",
        "stroke-width": trend.lead === "dot" ? "8" : "6",
      },
    };
  }
  yield { order: BASE, selector: partIs("icon"), rules: { "stroke-width": String(line) } };
  // Fonts of the same size aren't equally large: letters are made as high as those of the usual one, and so are digits.
  if (families.size > 0) {
    yield { order: BASE, selector: ".body", rules: { "font-size-adjust": "0.5" } };
    yield { order: BASE, selector: ".number", rules: { "font-size-adjust": "cap-height 0.7" } };
  }
  const color = trend?.color && paint(firstOf(trend.color), "shape", palette);
  const calm =
    '.trend .lines:not([data-role="ok"], [data-role="warning"], [data-role="danger"], [data-role^="series"])';
  if (color) yield { order: BASE, selector: calm, rules: { "--shape-level": color } };
  if (isGradient(trend?.color)) {
    const drawn = "var(--inked, var(--shape-level))";
    yield { order: BASE, selector: `${calm} > :is(.line, .light, .lead)`, rules: { stroke: drawn } };
    yield { order: BASE, selector: `${calm} > .area`, rules: { fill: drawn } };
  }
  for (const [part, isThere] of [
    ["index", heading?.number],
    ["rule", heading?.rule],
  ] as const)
    if (isThere) yield { order: BASE, selector: `${partIs("heading")} > ${partIs(part)}`, rules: { display: "block" } };
  if (heading?.icon === false)
    yield { order: BASE, selector: `${partIs("heading")} > ${partIs("icon")}`, rules: { display: "none" } };
}

/** What the stage has itself, or a card with a palette of its own. */
function rootRules({ whole, palette, pictures, families, ground, card }: Sheet): Rules {
  const rules: Rules = Object.fromEntries(
    Object.entries(palette).flatMap(([name, color]) => (isRole(name) ? [[`--own-${name}`, color]] : [])),
  );
  Object.assign(rules, readable(palette, behind(whole.styles.get("card")?.box?.fill, ground, palette)));
  rules.color = "var(--text-text)";
  if (!card) rules["--digit"] = digitOf(merged(whole.styles, "number:dial").text, families).toFixed(3);
  if (card) {
    const solid = within(card.own.opacity, 0, 100);
    return solid === undefined ? rules : { ...rules, "--solid": `${solid}%` };
  }
  const fill = filling(whole.background.fill, "own", palette, { pictures });
  if (fill) Object.assign(rules, backgroundRules(fill));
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
  "--thick",
  "--ring",
]);

function made(sheet: Sheet): { sheet: CSSStyleSheet; shape: string } {
  const root = sheet.card ? ".stage.stage.stage" : ".stage.stage";
  const all = [
    ...rulesOf(sheet),
    ...((sheet.card
      ? sheet.card.own.look && drawnRules(sheet.whole, `[data-dress="${sheet.card.id}"]`)
      : [...elementRules(sheet), ...onAccent(sheet), ...onChosen(sheet)]) ?? []),
  ];
  all.sort(inOrder);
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
  const own = rootRules(sheet);
  put(first, own);
  if (!sheet.card) {
    // A page with a hole in it: what the stage has behind everything is on the first of its layers then, which can be cut out.
    const back = Object.entries(own).filter(([name]) => name.startsWith("background"));
    put(`${root}[data-holes]`, { "background-color": "transparent", "background-image": "none" });
    put(`${root}[data-holes] > .back`, Object.fromEntries(back));
  }
  for (const { selector, rules } of all) put(`${root} :where(${selector})`, rules);
  return { sheet: to, shape: JSON.stringify(shape) };
}

/** The sheet of a stage; and what of it decides the size of a card, so that another palette finds none again. */
export const themeSheet = (whole: Whole, families: Families, pictures?: Pictures) =>
  made({ whole, palette: whole.palette, pictures, families, ground: behindCards(whole) });

/** The most cards with something of their own that are kept, for who tries one colour after another. */
const MOST = 60;
type Dressed = {
  id: number;
  sheet: CSSStyleSheet;
  /** Its colours, when they are its own. */
  palette?: Palette;
  /** Its colours that are none here. */
  lost: string[];
};
const kept = new WeakMap<Whole, Map<string, Dressed>>();
let last = 0;

interface Dress {
  whole: Whole;
  families: Families;
  pictures?: Pictures;
  /** What the cards stand on, when that isn't the theme's background. */
  ground?: string[];
}

/** The sheet of a card that differs from the others, and the number it is found by. Undefined for one that doesn't. */
export function cardSheet(
  { whole, families, pictures, ground = behindCards(whole) }: Dress,
  own: Own,
): Dressed | undefined {
  const { colors = {}, opacity, surface = "theme", look } = own;
  const fill = whole.styles.get("card")?.box?.fill;
  const on = (grounds: string[]) => behind(fill, grounds, whole.palette).join();
  // One that the theme lets be seen through differs too, where something else is behind it.
  const isPlain = Object.keys(colors).length === 0 && opacity === undefined && surface === "theme" && !look;
  if (isPlain && on(ground) === on(behindCards(whole))) return undefined;
  const all = kept.get(whole) ?? new Map<string, Dressed>();
  kept.set(whole, all);
  const key = JSON.stringify([colors, opacity, surface, look, ground, [...families]]);
  const known = all.get(key);
  if (known) return known;
  const { colors: changed, lost } = recolored(whole.colors, colors);
  const palette = resolve(changed);
  const card = { id: ++last, own };
  const { sheet } = made({ whole: lookedAt(whole, look), palette, pictures, families, ground, card });
  if (all.size >= MOST) all.delete(all.keys().next().value as string);
  all.set(key, { id: card.id, sheet, lost, palette: Object.keys(colors).length > 0 ? palette : undefined });
  return all.get(key);
}
