// Made-up values for everything that is declared: what a value usually is, when there is trouble, when nobody knows it, when it is long, and
// at its largest. The same each time, so two pictures can be laid beside each other.
import levels from "../../builtin/levels.json";
import { within } from "../engine/values/names";
import type { Source as SourceFile, Value, WireHistory, WireValue } from "../formats/types";

export const SAMPLES = ["usual", "trouble", "missing", "long", "largest"] as const;
export type Sample = (typeof SAMPLES)[number];

/** When it is on all pictures: a Wednesday evening. */
export const NOW = new Date(2026, 8, 30, 21, 48, 7).getTime();
const MINUTE = 60_000;

/** What a number with this unit often is, and about the most it can be. */
const NUMBERS: Record<string, [usual: number, largest: number]> = {
  "%": [42, 100],
  "°C": [58, 105],
  W: [88, 1250],
  Hz: [4.65e9, 5.95e9],
  rpm: [1240, 12_800],
  iB: [2.1e10, 9.9e14],
  B: [4.12e11, 9.9e14],
  "B/s": [6.4e6, 9.9e9],
  "bit/s": [6.1e6, 9.9e9],
  fps: [118, 999],
  ms: [8.4, 999],
  s: [5460, 863_000],
  dB: [-18.4, -60.2],
  V: [1.18, 1.52],
};
/** Values that are nothing like others with their unit. */
const OWN: Record<string, [usual: number, largest: number]> = {
  "display.hz": [144, 360],
  "net.use": [0.6, 100],
  "deck.sidegrid-1.columns": [3, 8],
  "deck.sidegrid-1.rows": [2, 4],
  "temps.limit": [95, 105],
  "power.parts.limit": [360, 1500],
};
/** What stands for any name is one of these. */
const namedOf = (name: string) => name.replace("*", "sidegrid-1");
/** Lists that are always this long. */
const ROWS: Record<string, number> = { "calendar.days": 31, "calendar.weekdays": 7, "weather.days": 7 };
/** Lists of many small things. */
const MANY: Record<string, [number, number]> = {
  "cpu.cores": [16, 64],
  "cpu.sidegrid-1.cores": [16, 64],
  cpus: [1, 2],
  gpus: [2, 3],
  "agents.claude.limits": [2, 3],
  "wavelink.channels": [5, 8],
  "agents.claude.days": [35, 35],
  "deck.sidegrid-1.keys": [6, 32],
};
/** What some fields of a list hold. */
const WORDS: Record<string, string[]> = {
  name: ["Example", "Harbour", "Lantern", "Meadow", "Pebble", "Quarry", "Ripple", "Summit", "Thicket", "Willow"],
  icon: ["mouse", "keyboard", "headset", "game", "mic", "phone", "battery"],
  text: ["Good evening", "That was close", "What is this song?", "See you tomorrow, and thanks for the stream"],
};
/** Lists whose names are nothing like others. */
const NAMES: Record<string, string[]> = { "calendar.weekdays": ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] };
const LONG = "Example with a name that is longer than most of them ever are";
/** The long ones that people really have. */
const LONGEST: Record<string, string[]> = {
  "cpu.name": ["AMD Ryzen 9 9950X3D 16-Core Processor"],
  "gpu.name": ["NVIDIA GeForce RTX 4070 Ti SUPER"],
  "cpus.name": ["Intel(R) Core(TM) Ultra 9 285K Processor"],
  "gpus.name": ["NVIDIA GeForce RTX 4070 Ti SUPER"],
  "net.name": ["Intel(R) Ethernet Controller I226-V"],
  "display.size": ["7680 x 2160"],
  "calendar.month": ["September"],
  "drives.name": ["Samsung SSD 990 PRO with Heatsink 4TB", "Seagate IronWolf Pro ST20000NT001", "Backup"],
  "batteries.name": ["Logitech G PRO X SUPERLIGHT 2 DEX", "Xbox Elite Wireless Controller Series 2"],
};

type Known = Record<string, Value>;

function numberOf(name: string, value: Value, sample: Sample, known: Known, i: number): number {
  const top =
    typeof value.max === "string" && known[value.max]
      ? numberOf(value.max, known[value.max], sample, known, 0)
      : value.max;
  const [usual, largest] = OWN[name] ?? NUMBERS[value.unit ?? ""] ?? [37, 99_999];
  const isTop = typeof top === "number";
  if (sample === "largest") return isTop ? top : largest;
  const bounds = typeof value.levels === "string" ? levels[value.levels] : value.levels;
  if (sample === "trouble" && bounds?.danger !== undefined) {
    const isShare = value.levels === "load" || value.levels === "full";
    return isShare && isTop
      ? (top * (bounds.danger + 1)) / 100
      : bounds.danger + ("low" in bounds && bounds.low ? -1 : 1);
  }
  // Rows differ, and so do values of the same kind.
  const share = 0.75 + ((name.length * 7 + i * 13) % 10) / 20;
  return isTop && value.unit !== "°C" ? top * 0.42 * share : usual * share;
}

function wordOf({ states = {}, map = {} }: Value, sample: Sample, i: number): string {
  const all = [...new Set([...Object.keys(states), ...Object.keys(map)])];
  const bad = all.find((word) => states[word] === "danger") ?? all.find((word) => states[word] === "warning");
  const longest = [...all].sort((a, b) => (map[b] ?? b).length - (map[a] ?? a).length)[0];
  if (sample === "trouble" && bad && i % 3 === 0) return bad;
  if (sample === "long" || sample === "largest") return longest ?? "word";
  return all[i % Math.max(all.length, 1)] ?? "word";
}

function textOf(name: string, sample: Sample, i: number): string {
  if (name === "icon") return WORDS.icon[i % WORDS.icon.length];
  const longest = LONGEST[name];
  if (sample === "long") return longest?.[i % longest.length] ?? (i > 0 ? `${LONG} ${i + 1}` : LONG);
  const words = WORDS[name.split(".").at(-1) ?? ""] ?? ["Example"];
  return `${words[i % words.length]} ${i < words.length ? (name.length % 9) + 1 : i}`;
}

function rowsOf(name: string, value: Value, sample: Sample, known: Known): unknown[] {
  const [usual, most] = MANY[name] ?? [ROWS[name] ?? 5, ROWS[name] ?? 24];
  const count = sample === "largest" ? most : usual;
  return Array.from({ length: count }, (_, i) => {
    const named = (field: string) => (OWN[`${name}.${field}`] ? `${name}.${field}` : field);
    // The end of a scale can be another field of the same row.
    const topOf = ({ max }: Value) => {
      const field = typeof max === "string" && max.startsWith("item.") ? max.slice(5) : "";
      const top = value.fields?.[field];
      return top ? numberOf(named(field), top, sample, known, i) : max;
    };
    const fields = Object.entries(value.fields ?? {}).map(([field, one]) => {
      // Of a row that is there, somebody knows the name.
      const isName = field === (value.key ?? "id") || field === "name";
      const own = `${name}.${field}`;
      if (sample === "long" && LONGEST[own]) return [field, textOf(own, sample, i)];
      if (field === "name" && NAMES[name]) return [field, NAMES[name][i]];
      return [
        field,
        sampled(named(field), { ...one, max: topOf(one) }, isName && sample === "missing" ? "usual" : sample, known, i),
      ];
    });
    return Object.fromEntries(fields);
  });
}

function sampled(name: string, value: Value, sample: Sample, known: Known, i = 0): unknown {
  if (sample === "missing") return null;
  switch (value.type ?? "number") {
    case "number":
      return name === "n" ? i + 1 : numberOf(name, value, sample, known, i);
    case "time":
      return name === "now" ? NOW : NOW - (i + 1) * 47 * MINUTE;
    case "bool":
      return true;
    case "word":
      return wordOf(value, sample, i);
    case "id":
      // As the rows are named, so a value that names one finds it.
      return `sidegrid-${i + 1}`;
    case "text":
      return textOf(name, sample, i);
    case "meter":
      return sample === "largest"
        ? { left: 100, right: 100 }
        : { left: 30 + ((i * 23) % 60), right: 26 + ((i * 31) % 60) };
    case "series":
      if (name.startsWith("audio."))
        // As music is: loud and deep, and less of what is high.
        return Array.from({ length: 32 }, (_, at) => Math.round(66 - at * 1.4 + Math.sin(at * 1.3) * 12));
      return Array.from({ length: 24 }, (_, at) => 12 + Math.sin(at / 3) * 6);
    case "picture":
    case "video":
      return `${name}-${i}`;
    case "color":
      return ["#c8542d", "#3f7fbf", "#5d9e4a"][i % 3];
    case "list":
      return rowsOf(name, value, sample, known);
    default:
      return null;
  }
}

/** How large the pictures are that aren't square, by a word of their names. */
const SIZES: [string, number, number][] = [
  ["banner", 920, 430],
  ["logo", 320, 110],
];
/** A picture for a value that is one: two colours and a round, in the size such a one has. */
export async function pictureOf(name: string): Promise<Blob | undefined> {
  const [, width, height] = SIZES.find(([word]) => name.includes(word)) ?? ["", 240, 240];
  const canvas = new OffscreenCanvas(width, height);
  const context = canvas.getContext("2d");
  if (!context) return undefined;
  const hue = [...name].reduce((sum, letter) => sum + letter.charCodeAt(0) * 7, 0) % 360;
  context.fillStyle = `hsl(${hue} 45% 38%)`;
  context.fillRect(0, 0, width, height);
  context.fillStyle = `hsl(${(hue + 50) % 360} 60% 66%)`;
  context.arc(width * 0.62, height * 0.55, height * 0.32, 0, 7);
  context.fill();
  return canvas.convertToBlob();
}

/** The same in the place of a clip or a stream. */
export async function playedOf(name: string) {
  const picture = await pictureOf(name);
  return picture && { address: URL.createObjectURL(picture), kind: "pictures" as const };
}

/** Every value there is, of one kind. `needs` are those without which a widget only says that there is nothing to show. */
export function valuesOf(sources: SourceFile[], sample: Sample, needs: string[]): Map<string, unknown> {
  const known: Known = Object.fromEntries(
    sources.flatMap(({ values = {} }) => Object.entries(values).map(([name, value]) => [namedOf(name), value])),
  );
  const one = ([name, value]: [string, Value]): [string, unknown] => {
    const isKept = sample === "missing" && needs.includes(name) && value.type !== "list";
    if (sample === "missing" && needs.includes(name) && value.type === "list")
      return [name, rowsOf(name, value, sample, known)];
    return [name, sampled(name, value, isKept ? "usual" : sample, known)];
  };
  return new Map(Object.entries(known).map(one));
}

/** What every value is, as the server says it. */
export const knownOf = (sources: SourceFile[]): WireValue[] =>
  sources.flatMap((source) =>
    Object.entries(source.values ?? {}).map(
      ([id, value]) =>
        ({
          ...value,
          id: namedOf(id),
          source: "sample",
          label: value.label ?? id,
          type: value.type ?? "number",
        }) as WireValue,
    ),
  );

/** What is read now of a value that keeps its readings, by its name: also a field of a row, such as gpus.sidegrid-1.load. */
export function nowOf(name: string, values: ReadonlyMap<string, unknown>, known: WireValue[]): unknown {
  if (values.has(name)) return values.get(name);
  const [field, key, ...list] = name.split(".").reverse();
  const id = list.reverse().join(".");
  const of = known.find((value) => value.id === id && value.fields?.[field]?.history);
  return of && within(values.get(id), [key, field], of.key ?? "id");
}

/** Readings that go up and down on their way to what is read now. */
export function historyOf(name: string, minutes: number, now: unknown): WireHistory | undefined {
  if (typeof now !== "number") return undefined;
  const [span, count] = [minutes * MINUTE, 120];
  const from = NOW - span;
  const points = Array.from({ length: count }, (_, i): [number, number, number, number] => {
    const at = now * (0.72 + 0.16 * Math.sin(i / 6) + 0.12 * Math.sin(i / 1.7) * Math.cos(i / 11));
    return [from + (i * span) / count, at, at, at];
  });
  const all = points.map(([, value]) => value);
  const [min, max] = [Math.min(...all), Math.max(...all)];
  const mean = all.reduce((sum, value) => sum + value, 0) / count;
  return { name, from, to: NOW, step: Math.round(span / count), points, min, mean, max };
}
