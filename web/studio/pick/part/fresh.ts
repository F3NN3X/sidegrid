// New parts: each kind with a value that is there, so it looks right at once and can be saved. Pure.
import type { Info } from "../../../engine/values/reading.ts";
import type { IconName, WirePartCommand, WireValue } from "../../../formats/types.ts";
import { fieldsIn, type Spec } from "./parts.ts";
import type { Fields } from "./words.ts";

/** What each kind is for, in the words of docs/formats/elements.md. */
export const ABOUT: Readonly<Record<string, string>> = {
  text: "A line of text, with values in it if you like",
  number: "A value with its unit",
  stat: "A value with its name on the same line",
  heading: "The title line of a widget",
  gauge: "Gauge in the current theme",
  bar: "Progress bar",
  trend: "Recent value history",
  rings: "Up to four values as rings inside each other",
  lamp: "Status light",
  symbol: "An icon by itself",
  row: "Parts side by side",
  col: "Parts below each other",
  repeat: "Repeat parts for each list item",
  table: "Rows that line up",
  button: "Touch button",
  fader: "A slider that sends what you choose",
  toggle: "A switch that sends what you choose",
  clock: "A clock face with hands",
  compass: "A compass with where the wind goes",
  sunpath: "The way of the sun, with where it is now",
  image: "A picture from a value, such as a cover",
  art: "The theme's picture of the weather",
  chart: "A graph of a list with times, such as a forecast",
  heat: "One coloured cell per item",
  blocks: "History as coloured blocks",
  share: "Proportion of the total for each item",
  range: "A stretch on a scale, such as the lowest to the usual",
  timeline: "Events with a current-time marker",
  swatch: "A dot in a colour from the data",
  meter: "Live audio level",
  spectrum: "Live frequency spectrum",
  video: "A camera or a clip",
  web: "Web page in a restricted frame",
  divider: "A thin line between two parts",
};

interface From {
  known: readonly WireValue[];
  /** What each one of the list has that the part would go through. */
  fields: Fields;
  icon: IconName;
  /** What can be done, by its name. */
  can: readonly WirePartCommand[];
}
type Test = (info: Info) => boolean;

/** These are on every PC, and say something at once. */
const FIRST = [
  "cpu.load",
  "gpu.load",
  "memory.load",
  "now",
  "drives",
  "calendar.events",
  "weather.days",
  "media.playing",
];
const typeOf = ({ type = "number" }: Info) => type;
const is =
  (...types: string[]): Test =>
  (info) =>
    types.includes(typeOf(info));
const isNumber = is("number");
const hasTop: Test = (info) => isNumber(info) && info.max !== undefined;
const isKept: Test = (info) => isNumber(info) && info.history === true;

/** The names of those that are so, of the list's own first. */
function names({ known, fields }: From, test: Test): string[] {
  const own = Object.entries(fields).flatMap(([id, info]) => (test(info) ? [`item.${id}`] : []));
  const rank = (id: string) => (FIRST.includes(id) ? FIRST.indexOf(id) : FIRST.length);
  const all = known.filter((one) => test(one as Info)).map(({ id }) => id);
  return [...own, ...all.toSorted((a, b) => rank(a) - rank(b))];
}

/** What people know one by, before anything else that is said of it. */
const NAMES = ["name", "title"];
type ListOf = { id: string; field: (test: Test) => string | undefined };
/** The first list whose items have all of these. */
function listWith({ known }: From, ...tests: Test[]): ListOf | undefined {
  const lists = known.filter(({ type, fields = {} }) => {
    const all = Object.values(fieldsIn(fields as Fields));
    return type === "list" && tests.every((test) => all.some(test));
  });
  const rank = ({ id }: WireValue) => (FIRST.includes(id) ? FIRST.indexOf(id) : FIRST.length);
  const [one] = lists.toSorted((a, b) => rank(a) - rank(b));
  const all = Object.entries(fieldsIn(one?.fields as Fields | undefined));
  const fields = all.toSorted(([a], [b]) => Number(NAMES.includes(b)) - Number(NAMES.includes(a)));
  return one && { id: one.id, field: (test) => fields.find(([, info]) => test(info))?.[0] };
}
const isTime = is("time");
const isText = is("text");

/** One of this kind. Undefined: nothing that it could show is there now. */
export function fresh(kind: string, from: From): Spec | undefined {
  const [value] = names(from, isNumber);
  const [top, second] = names(from, hasTop);
  const [kept] = names(from, isKept);
  const [state = value] = names(from, is("bool", "word"));
  const one = (type: string) => names(from, is(type))[0];
  const named = listWith(from, isText);
  const name = named && `{item.${named.field(isText)}}`;
  const count = named?.field(isNumber);
  const free = from.can.filter(({ command, connection }) => !command.with && !command.confirm && !connection);
  const does = free.find(({ name }) => name === "media.play") ?? free[0];
  const make = (): object | string | false | undefined => {
    switch (kind) {
      case "text": {
        const its = Object.keys(from.fields).filter((id) => isText(from.fields[id] as Info));
        const one = NAMES.find((id) => its.includes(id)) ?? its[0];
        return { text: one ? `{item.${one}}` : "Text" };
      }
      case "heading":
        return { heading: "Title", icon: from.icon };
      case "number":
        return value && { number: value };
      case "stat":
        return value && { stat: value };
      case "gauge":
        return top && { gauge: top, grow: 1 };
      case "bar":
        return top && { bar: top };
      case "trend":
      case "blocks":
        return kept && { [kind]: kept, ...(kind === "trend" && { grow: 1 }) };
      case "rings":
        return top && { rings: [top, ...(second ? [second] : [])], grow: 1 };
      case "range":
        return kept && { range: [`${kept}@min`, `${kept}@mean`], within: [`${kept}@min`, `${kept}@max`] };
      case "lamp":
        return state && { lamp: state };
      case "symbol":
        return { symbol: from.icon, size: "L" };
      case "row":
      case "col":
        return value && { [kind]: [{ symbol: from.icon }, { number: value }], gap: 8, align: "center" };
      case "repeat": {
        const each = { row: [{ text: name, grow: 1 }, ...(count ? [{ number: `item.${count}` }] : [])], gap: 8 };
        return named && { repeat: named.id, as: each, gap: 6, grow: 1 };
      }
      case "table": {
        const cells = [{ cell: { text: name }, grow: 1 }, ...(count ? [{ cell: { number: `item.${count}` } }] : [])];
        return named && { table: named.id, columns: cells, grow: 1 };
      }
      case "chart": {
        const list = listWith(from, isTime, isNumber);
        return list && { chart: list.id, at: list.field(isTime), of: [list.field(isNumber)], grow: 1 };
      }
      case "heat":
      case "share": {
        const list = listWith(from, isNumber);
        return list && { [kind]: list.id, of: list.field(isNumber), grow: 1 };
      }
      case "timeline": {
        const has = ({ fields = {} }: WireValue) => typeOf((fields.start ?? {}) as Info) === "time" && "end" in fields;
        const list = from.known.find((one) => one.type === "list" && has(one));
        const title = list?.fields?.title ? { as: { text: "{item.title}" } } : {};
        return list && { timeline: list.id, at: "start", to: "end", ...title, grow: 1 };
      }
      case "clock":
        return one("time") && { clock: "now", grow: 1 };
      case "compass":
        return from.known.some(({ id }) => id === "weather.wind.from") && { compass: "weather.wind.from", grow: 1 };
      case "sunpath":
        return (
          from.known.some(({ id }) => id === "weather.sunrise") && {
            sunpath: ["weather.sunrise", "weather.sunset"],
            stays: "weather.sun",
            grow: 1,
          }
        );
      case "image":
        return one("picture") && { image: one("picture"), grow: 1 };
      case "video":
        return one("video") && { video: one("video"), grow: 1 };
      case "art":
        return from.known.some(({ id }) => id === "weather.kind") && { art: "weather.kind", grow: 1 };
      case "swatch":
        return Object.keys(from.fields).length > 0 ? { swatch: "n" } : one("color") && { swatch: one("color") };
      case "meter":
        return one("meter") && { meter: one("meter"), grow: 1 };
      case "spectrum":
        return one("series") && { spectrum: one("series"), grow: 1 };
      case "button":
        // Without something to do it is none.
        return does && { button: does.command.title, tap: { do: does.name } };
      case "fader":
        return (
          from.can.some(({ name }) => name === "screen.brightness") && {
            fader: "screen.brightness",
            do: "screen.brightness",
          }
        );
      case "web":
        return { web: "https://example.com", grow: 1 };
      case "divider":
        return { divider: true };
      default:
        return undefined;
    }
  };
  return (make() || undefined) as Spec | undefined;
}
