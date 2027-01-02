// What can be said of each kind of part, in the words of docs/formats/elements.md. What a part has and isn't here is shown as it stands.
import type { Only } from "../value/found.ts";
import { MOST } from "./limits.ts";

export type Control =
  | { is: "value"; only?: Only }
  | { is: "values"; most: number; least: number }
  | { is: "text" }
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
const ALIGN = choice({ start: "Start", center: "Centre", end: "End" });
const MINUTES: Control = { is: "number", min: 1, max: 43200 };

const align = f("align", "Alignment", ALIGN);
const upright = f("upright", "Vertical", SWITCH);
const label = f("label", "Name", TEXT, "Leave blank to use the value name.");
const icon = f("icon", "Icon", ICON);
const spin = byCard(f("spin", "Turns", { is: "number", min: 0, max: 6000 }, "A speed in rpm, or a value that is on."));
const minutes = byCard(f("minutes", "History (minutes)", MINUTES));
const size = f(
  "size",
  "Size",
  choice({ XS: "XS", S: "S", M: "M", L: "L", XL: "XL", XXL: "XXL" }),
  "Relative size. The part scales to fit the card.",
);
const colour = f("state", "Colour", { is: "colour" }, "What it means right now. The theme says how that looks.");
const gap = f("gap", "Spacing", { is: "number", min: 0, max: 40 });
const fit = f("fit", "Fit", choice({ contain: "Fit entire image", cover: "Fill space" }));

/** How a value is read, when it differs from what the value itself says. */
const reading = [
  byCard(f("min", "Minimum", { is: "number", min: -1e9, max: 1e9 }, "Where its scale begins.")),
  byCard(f("max", "Maximum", { is: "number", min: -1e9, max: 1e9 }, "Where its scale ends.")),
];
/** The ways a value can be written, by their names in the file. */
export const FORMATS: Readonly<Record<string, string>> = {
  int: "No decimals",
  "1": "One decimal",
  "2": "Two decimals",
  "3": "Three decimals",
  compact: "Compact (1.2k)",
  signed: "Show sign (+/−)",
  time: "Minutes and seconds",
  hours: "As hours",
  days: "As days",
  ago: "Time elapsed",
  until: "Time remaining",
  clock: "As a time of day",
  seconds: "Time with seconds",
  short: "As a short time",
  date: "As a date",
  day: "Short weekday",
  weekday: "Weekday",
  letter: "Weekday initial",
  month: "Month and year",
  daynumber: "Day of month",
  d: "Only its days",
  h: "Only its hours",
  m: "Only its minutes",
  s: "Only its seconds",
};
const format = f("format", "Format", choice(FORMATS));
const list = [
  f("where", "Filter items", { is: "condition", none: "All of them are here." }),
  byCard(f("limit", "At most", { is: "number", min: 1, max: 100 })),
  f(
    "overflow",
    "When items don't fit",
    choice({
      more: "Show remaining count",
      turn: "Cycle through items",
      scroll: "Scroll",
      cut: "Hide extra items",
    }),
  ),
  f("empty", "Empty state", TEXT),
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
    f("justify", "Along", choice({ start: "Start", center: "Centre", end: "End", between: "Spread" })),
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
        "Text style",
        choice({ text: "Text", title: "Title", label: "Muted label", chip: "Chip, on a surface" }),
      ),
      size,
      colour,
      align,
      f("lines", "Maximum lines", { is: "number", min: 1, max: 12 }),
      byCard(f("blink", "Blink colons", SWITCH)),
    ],
  },
  number: {
    shows: [need("number", "Value", value(...PLAIN))],
    looks: [
      size,
      colour,
      align,
      f("bare", "Hide unit", SWITCH),
      format,
      byCard(
        f(
          "change",
          "Change over time",
          MINUTES,
          "Show percentage change over this many minutes instead of the current value.",
        ),
      ),
      byCard(
        f(
          "above",
          "Time above",
          { is: "number", min: -1e15, max: 1e15 },
          "Show how long it was above this in the last 24 hours, instead of the value. In the value's own unit, such as B or °C.",
        ),
      ),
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
      f("blocks", "Block count", { is: "number", min: 2, max: 20 }),
      f("wave", "Waveform", SWITCH),
      ...reading,
    ],
  },
  range: {
    shows: [
      need("range", "From and to", { is: "values", least: 2, most: 2 }),
      need("within", "Scale range", { is: "values", least: 2, most: 2 }),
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
      f("axis", "Show scale", SWITCH),
      byCard(f("mirror", "The first goes up, the others down", SWITCH)),
      ...reading,
    ],
  },
  chart: { shows: [need("chart", "List", value(...LIST))], looks: [f("axis", "Show scale", SWITCH), ...reading] },
  heat: {
    shows: [need("heat", "List", value(...LIST))],
    looks: [
      f("rows", "Rows", { is: "number", min: 1, max: 31 }),
      f("square", "Square cells", SWITCH),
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
    looks: [f("count", "Block count", { is: "number", min: 5, max: 120 })],
  },
  share: { shows: [need("share", "List", value(...LIST))], looks: [size] },
  swatch: { shows: [need("swatch", "Value", value("color"))], looks: [size] },
  repeat: {
    shows: [need("repeat", "List", value(...LIST)), ...list],
    looks: [byCard(gap), f("fill", "Fill available height", SWITCH), colour],
  },
  table: { shows: [need("table", "List", value(...LIST)), ...list], looks: [colour], touch: true },
  timeline: {
    shows: [need("timeline", "List", value(...LIST)), ...list.filter(({ key }) => key === "where" || key === "empty")],
    looks: [upright, colour],
  },
  clock: { shows: [need("clock", "Time", value("time")), byCard(f("showSeconds", "Second hand", SWITCH))] },
  compass: { shows: [need("compass", "Direction (degrees)", value("number"))] },
  sunpath: {
    shows: [
      need("sunpath", "Sunrise and sunset", { is: "values", least: 2, most: 2 }),
      f("stays", "Up or down all day", value("word", "text")),
    ],
  },
  image: {
    shows: [need("image", "Picture", value("picture")), f("letters", "Initials if no picture", TEXT)],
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
      f("waits", "Load when needed", SWITCH, "Shortly before it is scrolled into view. For long lists."),
    ],
  },
  video: {
    shows: [need("video", "Video", value("video")), f("still", "Preview image", value("picture"))],
    looks: [fit, f("sound", "Tap to unmute", SWITCH)],
  },
  art: { shows: [need("art", "Weather", value("word"))], looks: [size] },
  web: {
    shows: [
      need("web", "Address", TEXT),
      byCard(f("minutes", "Reload interval (minutes)", { is: "number", min: 0, max: 1440 })),
      byCard(f("full", "Full screen button", SWITCH)),
      byCard(f("reload", "Reload button", SWITCH)),
      byCard(f("fullMinutes", "Close full screen after (minutes)", { is: "number", min: 0, max: 1440 }, "0: never.")),
    ],
  },
  button: {
    shows: [need("button", "Text", TEXT, "Leave blank for an icon only."), icon],
    looks: [size, colour],
    touch: true,
  },
  fader: { shows: [need("fader", "Value", value("number")), label], looks: [colour, ...reading] },
  toggle: { shows: [need("toggle", "Value", value(...PLAIN)), label], looks: [size, colour] },
};

const WHEN: readonly Field[] = [
  byCard(f("if", "Show when", { is: "condition", none: "Always visible." })),
  f("grow", "Share of remaining space", { is: "number", min: 0, max: 20 }),
  f(
    "drop",
    "Hide priority",
    { is: "number", min: 1, max: 20 },
    "Higher numbers hide first. Leave blank to keep visible.",
  ),
];
const TOUCH: readonly Field[] = [f("tap", "On a tap", { is: "action" }), f("hold", "On hold", { is: "action" })];

/** What can be said of a part, in groups. */
export function fieldsOf(kind: string | undefined, spec: object): readonly Fields[] {
  const { shows = [], looks = [], touch } = (kind !== undefined && OF[kind]) || {};
  const isTouched = touch === true || (touch === "tile" && "box" in spec && spec.box === "tile");
  const all = [
    { title: "What it shows", fields: shows },
    { title: "Appearance", fields: looks },
    // Of something that isn't known here it is told as it stands.
    { title: "Visibility", fields: kind === undefined ? [] : WHEN },
    { title: "Touch actions", fields: isTouched ? TOUCH : [] },
  ];
  return all.filter(({ fields }) => fields.length > 0);
}

const ITS_PARTS = ["col", "row", "as", "middle", "columns"];
/** What is in its file and has no field here, by its name there. */
export function othersIn(kind: string | undefined, spec: object): [name: string, value: unknown][] {
  // What differs in a shared part has fields of its own.
  if (kind === "piece") return [];
  const known = new Set(fieldsOf(kind, spec).flatMap(({ fields }) => fields.map(({ key }) => key)));
  return Object.entries(spec).filter(([key]) => !known.has(key) && !(ITS_PARTS.includes(key) && kind !== undefined));
}

/** The words for a colour that a part has by what it means. */
export const COLOURS = [
  { value: "ok", title: "Normal" },
  { value: "info", title: "Information" },
  { value: "warning", title: "Warning" },
  { value: "danger", title: "Error" },
  { value: "on", title: "On" },
  { value: "off", title: "Off" },
  { value: "current", title: "Selected" },
  { value: "up", title: "Increased" },
  { value: "down", title: "Decreased" },
] as const;

/** The words for the colour of a line or a ring. */
export const ROLES = [
  { value: "lit", title: "Theme default" },
  ...[1, 2, 3, 4, 5, 6].map((n) => ({ value: `series-${n}`, title: `Colour ${n}` })),
];
