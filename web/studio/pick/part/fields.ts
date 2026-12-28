// What can be said of each kind of part, in the words of docs/formats/elements.md. What a part has and isn't here is shown as it stands.
import type { Only } from "../value/found.ts";
import { MOST } from "./limits.ts";

export type Control =
  | { is: "value"; only?: Only }
  | { is: "values"; most: number; least: number }
  | { is: "text"; long?: number }
  | { is: "choice"; options: readonly { value: string; title: string }[] }
  | { is: "number"; min: number; max: number }
  | { is: "switch" }
  | { is: "icon" }
  | { is: "colour" }
  | { is: "roles"; of: string }
  | { is: "condition"; none: string }
  | { is: "action" };

export interface Field {
  /** Its name in the file. */
  key: string;
  title: string;
  hint?: string;
  control: Control;
  /** It can't be without. */
  isNeeded?: boolean;
  /** Its file takes a setting there too, so that each card can choose it. A value, a text, an icon and an action always do. */
  byCard?: boolean;
}
export interface Fields {
  title: string;
  fields: readonly Field[];
}

const f = (key: string, title: string, control: Control, hint?: string): Field => ({ key, title, control, hint });
const need = (key: string, title: string, control: Control, hint?: string): Field => ({
  ...f(key, title, control, hint),
  isNeeded: true,
});
const byCard = (field: Field): Field => ({ ...field, byCard: true });
const choice = (options: Readonly<Record<string, string>>): Control => ({
  is: "choice",
  options: Object.entries(options).map(([value, title]) => ({ value, title })),
});

const PLAIN = ["number", "text", "word", "bool", "time"] as const;
const LIST = ["list"] as const;
const value = (...only: NonNullable<Only>): Control => ({ is: "value", only });
const TEXT: Control = { is: "text" };
const SWITCH: Control = { is: "switch" };
const ICON: Control = { is: "icon" };
const ALIGN = choice({ start: "At the start", center: "In the middle", end: "At the end" });
const MINUTES: Control = { is: "number", min: 1, max: 43200 };

const align = f("align", "Where it stands", ALIGN);
const upright = f("upright", "Stands instead of lies", SWITCH);
const label = f("label", "Name", TEXT, "Left out, the value's own name.");
const icon = f("icon", "Icon", ICON);
const spin = byCard(f("spin", "Turns", { is: "number", min: 0, max: 6000 }, "A speed in rpm, or a value that is on."));
const minutes = byCard(f("minutes", "Minutes back", MINUTES));
const size = f(
  "size",
  "Size",
  choice({ XS: "XS", S: "S", M: "M", L: "L", XL: "XL", XXL: "XXL" }),
  "A step, not pixels: everything is made as large as the card allows.",
);
const colour = f("state", "Colour", { is: "colour" }, "What it means right now. The theme says how that looks.");
const gap = f("gap", "Space between them", { is: "number", min: 0, max: 40 });
const fit = f("fit", "How it lies", choice({ contain: "All of it", cover: "Fills the space" }));

/** How a value is read, when it differs from what the value itself says. */
const reading = [
  byCard(f("min", "Lowest", { is: "number", min: -1e9, max: 1e9 }, "Where its scale begins.")),
  byCard(f("max", "Highest", { is: "number", min: -1e9, max: 1e9 }, "Where its scale ends.")),
];
/** The ways a value can be written, by their names in the file. */
export const FORMATS: Readonly<Record<string, string>> = {
  int: "Without decimals",
  "1": "One decimal",
  "2": "Two decimals",
  "3": "Three decimals",
  compact: "Short, as 1.2k",
  signed: "With + or −",
  time: "As minutes and seconds",
  hours: "As hours",
  days: "As days",
  ago: "How long ago",
  until: "How long until",
  clock: "As a time of day",
  seconds: "As a time with seconds",
  short: "As a short time",
  date: "As a date",
  day: "As a short day of the week",
  weekday: "As a day of the week",
  letter: "As the letter of its day of the week",
  month: "As a month and its year",
  daynumber: "As the day of the month",
  d: "Only its days",
  h: "Only its hours",
  m: "Only its minutes",
  s: "Only its seconds",
};
const format = f("format", "How it is written", choice(FORMATS));
const list = [
  f("where", "Only those for which", { is: "condition", none: "All of them are here." }),
  byCard(f("limit", "At most", { is: "number", min: 1, max: 100 })),
  f(
    "overflow",
    "When there's no room for all",
    choice({
      more: "Say how many more",
      turn: "Show them in turn",
      scroll: "Scroll",
      cut: "Leave them out",
    }),
  ),
  f("empty", "When there is none", TEXT),
];

interface Kind {
  /** What it shows. */
  shows?: readonly Field[];
  /** How that looks. */
  looks?: readonly Field[];
  /** It does something on a touch. `tile`: only with a surface of its own. */
  touch?: true | "tile";
}

const line: Kind = {
  looks: [
    gap,
    f("align", "Across", ALIGN),
    f(
      "justify",
      "Along",
      choice({ start: "At the start", center: "In the middle", end: "At the end", between: "Spread" }),
    ),
    f("box", "Surface", choice({ tile: "A tile", plain: "A tile while it has a colour" })),
    colour,
  ],
  touch: "tile",
};

const OF: Readonly<Record<string, Kind>> = {
  col: line,
  row: line,
  heading: { shows: [need("heading", "Title", TEXT), icon, f("note", "At the end", TEXT)], looks: [colour] },
  text: {
    shows: [need("text", "Text", TEXT)],
    looks: [
      f(
        "style",
        "Kind of text",
        choice({ text: "Text", title: "Title", label: "Label, quieter", chip: "Chip, on a surface" }),
      ),
      size,
      colour,
      align,
      f("lines", "At most so many lines", { is: "number", min: 1, max: 12 }),
      byCard(f("blink", "Its colons blink", SWITCH)),
    ],
  },
  number: {
    shows: [need("number", "Value", value(...PLAIN))],
    looks: [
      size,
      colour,
      align,
      f("bare", "Without its unit", SWITCH),
      format,
      byCard(f("change", "How much it changed", MINUTES, "Instead of the value, in per cent, over so many minutes.")),
    ],
  },
  stat: {
    shows: [need("stat", "Value", value(...PLAIN)), label, icon],
    looks: [size, colour, f("over", "The name above the value", SWITCH), format],
  },
  symbol: {
    shows: [need("symbol", "Icon", ICON), f("fill", "Filled as far as", value("number")), spin],
    looks: [size, colour],
  },
  lamp: { shows: [need("lamp", "Value", value(...PLAIN))], looks: [size, colour] },
  gauge: { shows: [need("gauge", "Value", value("number")), label, icon], looks: [colour, ...reading, format] },
  rings: {
    shows: [need("rings", "Values", { is: "values", least: 1, most: MOST.rings }, "The first is the outermost.")],
    looks: [f("roles", "Colours", { is: "roles", of: "rings" }), colour, ...reading],
  },
  bar: {
    shows: [need("bar", "Value", value("number"))],
    looks: [
      size,
      colour,
      upright,
      f("blocks", "Made of so many blocks", { is: "number", min: 2, max: 20 }),
      f("wave", "As a wave of sound", SWITCH),
      ...reading,
    ],
  },
  range: {
    shows: [
      need("range", "From and to", { is: "values", least: 2, most: 2 }),
      need("within", "Lowest and highest of the scale", { is: "values", least: 2, most: 2 }),
    ],
    looks: [size, colour],
  },
  meter: { shows: [need("meter", "Value", value("meter"))], looks: [upright] },
  spectrum: { shows: [need("spectrum", "Value", value("series"))] },
  trend: {
    shows: [need("trend", "Values", { is: "values", least: 1, most: MOST.lines }), minutes],
    looks: [
      f("roles", "Colours", { is: "roles", of: "trend" }),
      colour,
      f("axis", "Shows the scale", SWITCH),
      byCard(f("mirror", "The first goes up, the others down", SWITCH)),
      ...reading,
    ],
  },
  chart: { shows: [need("chart", "List", value(...LIST))], looks: [f("axis", "Shows the scale", SWITCH), ...reading] },
  heat: {
    shows: [need("heat", "List", value(...LIST))],
    looks: [
      f("rows", "Rows", { is: "number", min: 1, max: 31 }),
      f("square", "Every place is a square", SWITCH),
      byCard(
        f(
          "ramp",
          "Colours",
          choice({
            thermal: "Thermal",
            viridis: "Viridis",
            magma: "Magma",
            ice: "Ice",
            synth: "Synth",
            mono: "Mono",
          }),
        ),
      ),
      ...reading,
    ],
  },
  blocks: {
    shows: [need("blocks", "Value", value(...PLAIN)), minutes],
    looks: [f("count", "How many blocks", { is: "number", min: 5, max: 120 })],
  },
  share: { shows: [need("share", "List", value(...LIST))], looks: [size] },
  swatch: { shows: [need("swatch", "Value", value("color"))], looks: [size] },
  repeat: {
    shows: [need("repeat", "List", value(...LIST)), ...list],
    looks: [byCard(gap), f("fill", "Shares all the height there is", SWITCH), colour],
  },
  table: { shows: [need("table", "List", value(...LIST)), ...list], looks: [colour], touch: true },
  timeline: {
    shows: [need("timeline", "List", value(...LIST)), ...list.filter(({ key }) => key === "where" || key === "empty")],
    looks: [upright, colour],
  },
  clock: { shows: [need("clock", "Time", value("time")), byCard(f("showSeconds", "A hand for the seconds", SWITCH))] },
  image: {
    shows: [need("image", "Picture", value("picture")), f("letters", "Letters of, without a picture", TEXT)],
    looks: [
      f(
        "style",
        "Frame",
        choice({
          plain: "None",
          cover: "As a cover",
          avatar: "As a portrait",
          disc: "Round, as a disc",
          record: "As a black record",
        }),
      ),
      size,
      fit,
      align,
      spin,
    ],
  },
  video: {
    shows: [need("video", "Video", value("video")), f("still", "Picture until it plays", value("picture"))],
    looks: [fit, f("sound", "A touch turns the sound on", SWITCH)],
  },
  art: { shows: [need("art", "Weather", value("word"))], looks: [size] },
  web: {
    shows: [
      need("web", "Address", TEXT),
      byCard(f("minutes", "Loads again after minutes", { is: "number", min: 0, max: 1440 })),
    ],
  },
  button: {
    shows: [need("button", "Text", TEXT, "Empty when it only has an icon."), icon],
    looks: [size, colour],
    touch: true,
  },
  fader: { shows: [need("fader", "Value", value("number")), label], looks: [colour, ...reading] },
  toggle: { shows: [need("toggle", "Value", value(...PLAIN)), label], looks: [size, colour] },
};

const WHEN: readonly Field[] = [
  byCard(f("if", "Only while", { is: "condition", none: "It is always here." })),
  f("grow", "Its share of the room left", { is: "number", min: 0, max: 20 }),
  f(
    "drop",
    "May go when it's tight",
    { is: "number", min: 1, max: 20 },
    "The highest goes first. Without one it stays.",
  ),
];
const TOUCH: readonly Field[] = [
  f("tap", "On a tap", { is: "action" }),
  f("hold", "When a finger stays on it", { is: "action" }),
];

/** What can be said of a part, in groups. */
export function fieldsOf(kind: string | undefined, spec: object): readonly Fields[] {
  const { shows = [], looks = [], touch } = (kind !== undefined && OF[kind]) || {};
  const isTouched = touch === true || (touch === "tile" && "box" in spec && spec.box === "tile");
  const all = [
    { title: "What it shows", fields: shows },
    { title: "How it looks", fields: looks },
    // Of something that isn't known here it is told as it stands.
    { title: "When it's shown", fields: kind === undefined ? [] : WHEN },
    { title: "On a touch", fields: isTouched ? TOUCH : [] },
  ];
  return all.filter(({ fields }) => fields.length > 0);
}

const ITS_PARTS = ["col", "row", "as", "middle", "columns"];
/** What is in its file and has no field here, by its name there. */
export function othersIn(kind: string | undefined, spec: object): [name: string, value: unknown][] {
  const known = new Set(fieldsOf(kind, spec).flatMap(({ fields }) => fields.map(({ key }) => key)));
  return Object.entries(spec).filter(([key]) => !known.has(key) && !(ITS_PARTS.includes(key) && kind !== undefined));
}

/** The words for a colour that a part has by what it means. */
export const COLOURS = [
  { value: "ok", title: "All is well" },
  { value: "info", title: "Worth knowing" },
  { value: "warning", title: "Warning" },
  { value: "danger", title: "Something is wrong" },
  { value: "on", title: "On" },
  { value: "off", title: "Off" },
  { value: "current", title: "The one that's chosen" },
  { value: "up", title: "It went up" },
  { value: "down", title: "It went down" },
] as const;

/** The words for the colour of a line or a ring. */
export const ROLES = [
  { value: "lit", title: "The theme's own" },
  ...[1, 2, 3, 4, 5, 6].map((n) => ({ value: `series-${n}`, title: `Colour ${n}` })),
];
