// What several sections are looked at with. Everything in it is made up.
import { readFileSync } from "node:fs";

/** A name that is longer than there is room for. */
export const LONG = "The long one in the living room behind the big television set";
export const range = (count) => Array.from({ length: count }, (_, i) => i);

/** Where these words stand. */
export const text = (words) => (p) => p.getByText(words, { exact: true });
export const button = (p, name) => p.getByRole("button", { name, exact: true });

const PARTS = ["CPU", "GPU", "Memory", "Board", "Drive", "Network"];
const READINGS = [
  ["temperature", 54, "°C"],
  ["load", 23, "%"],
  ["power", 87.5, "W"],
  ["clock", 5120, "MHz"],
  ["fan", 1240, "RPM"],
];
const PC = new URL("../../crates/sidegrid-sources/tests/fixtures/pc-sensors.json", import.meta.url);
const more = Object.fromEntries(
  range(300).map((i) => {
    const part = `${PARTS[i % PARTS.length]} ${Math.floor(i / 30) + 1}`;
    const [reading, value, unit] = READINGS[i % READINGS.length];
    const name = i === 7 ? `${LONG}, ${reading}` : `${part} ${reading}`;
    return [`libre._made_${i}_up`, { name, value: value + (i % 9), unit }];
  }),
);
const devices = [
  { name: "Example mouse", kind: "mouse", percent: 42, charging: "yes" },
  { name: "Example keyboard", kind: "keyboard", percent: 78, via: "Bluetooth" },
  { name: LONG, kind: "headset", percent: 9, low: "yes", via: "USB" },
  { name: "Example controller", kind: "controller", connected: "no" },
];
const batteries = Object.fromEntries(
  devices.flatMap((device, i) =>
    Object.entries(device).map(([entry, value]) => [
      `plugins.RustPanel.Battery.dev-0000000${i}.${entry}`,
      { name: entry, ...(entry === "percent" ? { value, unit: "%" } : { text: value, unit: "" }) },
    ]),
  ),
);
/** What the stand-in for the sensor program says: those of a PC that never was, its batteries, and 300 more. */
export const sensors = { ...JSON.parse(readFileSync(PC, "utf8")).sensors, ...batteries, ...more };

/** What Windows says of the monitors, wherever a state has none of its own: never those of whoever runs this. */
export const monitors = [
  { title: "Example 27", width: 2560, height: 1440, path: "made-up-1", main: true, shared: false },
  { title: "Example bar", width: 1920, height: 550, path: "made-up-2", main: false, shared: false },
];

const program = (id, title, run, more) => ({ id, title, run, ...more });
/** Two games that the user added: one whose program may start, and one whose program may not any more. */
export const games = {
  own: [
    { id: "paper", title: "Paper Moon", program: "editor-0123456789ab" },
    { id: "long", title: LONG.slice(0, 60), program: "gone-0123456789ab" },
  ],
};
/** What the server says where a key may start two programs. */
export const programs = {
  "/api/files/settings": {
    format: 1,
    safety: {
      approved: [
        program("editor-0123456789ab", "Editor", "C:\\Program Files\\Editor\\editor.exe", {
          with: ["--open", "D:\\Work & notes\\to do.txt"],
        }),
        program("long-0123456789ab", `${LONG}`.slice(0, 60), `D:\\Tools\\${"another folder\\".repeat(8)}recorder.exe`),
      ],
    },
  },
  "/api/programs": {
    programs: [
      program("a1", "Browser", "C:\\Program Files\\Browser\\browser.exe"),
      program("a2", "Editor", "C:\\Program Files\\Editor\\editor.exe"),
      program("a3", "Music", "C:\\Users\\you\\AppData\\Local\\Music\\music.exe"),
    ],
  },
  "/api/starts": {
    lacks: { "long-0123456789ab": "Program not found. Check the file path." },
    starts: [
      ["started", "Desk"],
      ["handed", "Desk", { title: "Harbour Lights", program: "steam-10" }],
      ["failed", "Desk", { say: "This program requires administrator rights. Choose a different program." }],
      ["tried", undefined],
      ["off", LONG],
      ["unknown", "Tablet", { title: undefined, program: "somebodys-tool-ba9876543210" }],
    ].map(([came, display, more], n) => ({
      at: Date.UTC(2026, 11, 22, 18, 40 - n, 7),
      program: "editor-0123456789ab",
      title: "Editor",
      came,
      display,
      ...more,
    })),
  },
};

/** Two other PCs with Rust Panel, of which one is off, and all values with those of the first. */
export const otherPcs = [
  { id: "gaming-pc", title: "Gaming PC", state: "ok", address: "http://192.0.2.20:39210", secrets: ["key"] },
  {
    ...{ id: "attic", title: "Attic", state: "wrong", address: "http://192.0.2.21:39210", secrets: [] },
    say: "No response. Turn on the other PC and start Rust Panel with its Data API on.",
  },
].map((one) => ({ ...one, for: "sensors-pc", fields: {}, version: "1" }));
export const withOtherPcs = (all) => ({
  sources: [
    ...all.sources.filter(({ id }) => !id.startsWith("sensors-pc")),
    ...otherPcs.map(({ id, title }) => ({ id: `sensors-pc.${id}`, title, reader: "sensors-pc" })),
  ],
  values: [
    ...all.values,
    ...all.values
      .filter(({ source }) => source === "sensors")
      .map((one) => ({
        ...{ ...one, id: one.id.replace("sensors.", "sensors-pc.gaming-pc.") },
        source: "sensors-pc.gaming-pc",
      })),
  ],
});

/** What the server says on its live line: each event by its name, after the one that it opens with. */
export const stream = (...events) =>
  [["open", { connection: "made-up", version: 1, every: 10_000 }], ...events]
    .map(([event, data]) => `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`)
    .join("");

/** A screen as wide as a bar, with a rail for its pages. */
export const barScreen = (title, pages, more) => ({
  format: 1,
  title,
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages,
  pinned: [{ id: "rail", edge: "left", size: 72, rail: [{ pages: true }] }],
  ...more,
});

/** A taller one, in the theme it is asked in. */
export const tallScreen = (title, theme, pages) => ({
  format: 1,
  title,
  size: { width: 1920, height: 720 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme,
  pages,
});

/** Two places that weather can be of. */
export const places = {
  "/api/connections": {
    connections: ["Oslo", LONG.slice(0, 40)].map((title, i) => ({
      ...{ id: `place-${i}`, title, for: "weather", state: "ok", fields: {}, secrets: [], version: "1" },
    })),
  },
};
