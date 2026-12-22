// Changing a widget: in three sizes, a part of it, its values, and the first save.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { button, LONG } from "../made-up.mjs";

const card = (id, widget, at, settings) => ({ id, widget, at, ...(settings && { settings }) });
const screen = (title, theme, pages) => ({
  format: 1,
  title,
  size: { width: 1920, height: 720 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme,
  pages,
});
const gauge = {
  format: 1,
  title: "My gauge",
  icon: "cpu",
  size: { min: { width: 140, height: 120 }, usual: { width: 280, height: 220 } },
  view: {
    col: [
      { gauge: "cpu.load", grow: 1, max: 100, levels: { warning: 60, danger: 90 } },
      { row: [{ text: "{cpu.temp} now" }, { trend: ["cpu.load", "gpu.load"], roles: ["lit", "series-3"], grow: 1 }] },
      { text: "Hot", if: { value: "cpu.temp", above: 200 }, state: { danger: "cpu.temp" } },
    ],
  },
};
const files = {
  "widgets/look-built": gauge,
  "widgets/look-title": { ...gauge, title: LONG.slice(0, 60) },
  "themes/look-chalk": {
    format: 1,
    title: "Chalk",
    colors: { screen: "#f2efe8", card: "#ffffff", text: "#26221c", accent: "#b4532a" },
  },
  "screens/look-bench": screen("Desk", "sidegrid/classic", [
    {
      id: "main",
      title: "Main",
      cards: [
        card("cpu", "sidegrid/cpu", [0, 0, 4, 6]),
        card("own", "mine/look-built", [4, 0, 4, 6]),
        card("strip", "sidegrid/strip", [0, 6, 12, 3]),
        card("fans", "sidegrid/drives", [8, 0, 4, 6]),
      ],
    },
    { id: "second", title: "Second", cards: [card("again", "mine/look-built", [0, 0, 6, 12])] },
  ]),
  "screens/look-chalky": screen("Kitchen", "mine/look-chalk", [
    { id: "main", title: "Main", cards: [card("cpu", "sidegrid/cpu", [0, 0, 4, 6])] },
  ]),
};
/** A widget whose view comes from a script. */
function before(folder) {
  const own = join(folder, "mine/widgets/drawn");
  mkdirSync(own, { recursive: true });
  const doc = { format: 1, title: "By a script", icon: "cpu", script: "view.js", reads: ["cpu.load"] };
  writeFileSync(join(own, "widget.json"), JSON.stringify(doc));
  writeFileSync(
    join(own, "view.js"),
    'export const view = () => ({ col: [{ heading: "By a script" }, { row: [{ gauge: "cpu.load", grow: 1 }, { number: "cpu.load" }] }] });\n',
  );
}

/** All sizes are drawn, and the smallest is found. */
const drawn = (p) =>
  p.waitForFunction((quiet) => {
    const hosts = [...document.querySelectorAll("main [inert] .host")].map((host) => host.shadowRoot);
    const now = `${hosts.map((root) => root?.querySelectorAll("*").length).join()}${document.querySelector("main").textContent}`;
    if (window.drawn?.now !== now) window.drawn = { now, since: performance.now() };
    return (
      hosts.length > 1 &&
      hosts.every((root) => root?.querySelector(".body")) &&
      performance.now() - window.drawn.since > quiet
    );
  }, 900);
const usual = { until: (p) => p.locator("main figure"), open: drawn };
const pick = (name) => (p) => p.getByRole("tree").getByRole("treeitem", { name }).first().click();
const from = "builder/sidegrid/cpu/look-bench/cpu";

export const states = [
  { name: "usual", files, before, at: from, ...usual },
  { name: "gauge", at: from, ...usual, act: pick(/^Gauge/) },
  { name: "text", at: "builder/mine/look-built/look-bench/own", ...usual, act: pick(/^Text .* now/) },
  { name: "graph", at: "builder/mine/look-built/look-bench/own", ...usual, act: pick(/^Graph/) },
  { name: "hidden", at: "builder/mine/look-built/look-bench/own", ...usual, act: pick(/^Text Hot/) },
  { name: "of-a-list", at: "builder/sidegrid/drives/look-bench/fans", ...usual, act: pick(/^Bar/) },
  { name: "row", at: from, ...usual, act: pick(/^(Row|Column)/) },
  { name: "key", at: "builder/sidegrid/now-playing", ...usual, act: pick(/^Key/) },
  { name: "strip", at: "builder/sidegrid/strip/look-bench/strip", ...usual, act: pick(/^Text/) },
  { name: "own", at: "builder/mine/look-built/look-bench/own", ...usual },
  { name: "long", at: "builder/mine/look-title", ...usual },
  { name: "script", at: "builder/mine/drawn", ...usual },
  {
    name: "values",
    at: from,
    ...usual,
    async act(p) {
      await pick(/^Gauge/)(p);
      await p.getByRole("radio", { name: "Values" }).click();
    },
  },
  {
    name: "theme",
    at: from,
    ...usual,
    act: (p) => p.getByLabel("In the theme of").selectOption({ label: "Kitchen" }),
  },
  {
    name: "save",
    at: from,
    ...usual,
    async act(p) {
      await p.getByLabel("What it shows, in a sentence").fill("The processor as I like it.");
      await button(p, "Save as your own").click();
    },
  },
  {
    name: "wrong",
    at: "builder/mine/look-title",
    ...usual,
    answers: {
      "/api/check/widgets/look-title": {
        findings: [{ level: "error", at: "view.col[0].gauge", problem: "there is no value cpu.lod" }],
      },
    },
  },
  {
    name: "wrong-part",
    at: "builder/mine/look-title",
    ...usual,
    answers: {
      "/api/check/widgets/look-title": {
        findings: [
          { level: "error", at: "view.col[0].gauge", problem: 'a gauge needs a top, and "mem.free" has none' },
        ],
      },
    },
    act: pick(/^Gauge/),
  },
  { name: "gone", at: "builder/acme.rack/rack", until: (p) => p.getByText("This widget isn't there") },
  {
    name: "waiting",
    at: from,
    answers: { "/api/parts": "gone" },
    until: (p) => p.getByRole("heading", { name: "Change a widget" }),
  },
];
