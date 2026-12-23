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
const LIST = "Load of the graphics card below the desk";
/** With settings of its own, presets and arrangements, on two screens that have chosen something. */
const ready = {
  ...gauge,
  title: "My choices",
  settings: [
    { id: "what", type: "value", title: "What the gauge shows", default: "cpu.load", only: ["number"] },
    {
      id: "way",
      type: "choice",
      title: "How it says the rest",
      hint: "Below the gauge.",
      options: [
        { value: "words", title: "In words" },
        { value: "graph", title: "As a graph" },
        { value: "none", title: LIST },
      ],
      default: "words",
    },
    {
      id: "lines",
      type: "list",
      title: "Lines",
      fields: [
        { id: "name", type: "text", title: "Name", default: "" },
        { id: "is", type: "value", title: "Value", default: "gpu.load" },
      ],
      default: [{ name: "One", is: "gpu.load" }],
      max: 6,
    },
  ],
  presets: [
    { id: "calm", title: "Calm", settings: { way: "none" } },
    { id: "all", title: LIST, settings: { way: "graph", what: "gpu.load" } },
  ],
  view: {
    col: [
      { gauge: "{set.what}", grow: 1, max: 100 },
      { text: "It is {cpu.temp} now", if: { value: "set.way", is: "words" } },
      { trend: "{set.what}", grow: 1, if: { value: "set.way", is: "graph" } },
    ],
  },
  layouts: {
    low: { row: [{ gauge: "cpu.load", max: 100 }, { number: "cpu.temp" }] },
    "very-wide-and-lit": { number: "cpu.load" },
  },
  pick: [{ use: "low", below: { width: 260, height: 180 } }],
};
const many = (count, make) => Array.from({ length: count }, (_, i) => make(i + 1));
/** As much of everything as a widget can have. */
const full = {
  ...gauge,
  title: "My everything",
  settings: many(60, (n) => ({ id: `s${n}`, type: "switch", title: `Setting ${n}`, default: true })),
  presets: many(24, (n) => ({ id: `p${n}`, title: `Preset ${n}`, settings: { s1: false } })),
  layouts: Object.fromEntries(many(12, (n) => [`way-${n}`, { number: "cpu.load" }])),
  pick: many(12, (n) => ({ use: `way-${n}`, below: { width: 20 + n } })),
};
/** A list that the cards fill in, and a part that says something by one of its fields. */
const lines = {
  ...gauge,
  title: "My lines",
  settings: [{ ...ready.settings[2], default: [] }],
  view: { repeat: "set.lines", as: { text: "{item.name}" } },
};
const plain = { ...gauge, title: "My greeting", view: { col: [{ text: "Hello" }, { gauge: "cpu.load", grow: 1 }] } };
const hall = (settings) =>
  screen("Hall", "sidegrid/classic", [
    { id: "main", title: "Main", cards: [card("greeting", "mine/look-plain", [0, 0, 4, 6], settings)] },
  ]);
const files = {
  "widgets/look-full": full,
  "widgets/look-lines": lines,
  "screens/look-shop": screen("Shop", "sidegrid/classic", [
    {
      id: "main",
      title: "Main",
      cards: [card("list", "mine/look-lines", [0, 0, 4, 6], { lines: [{ name: "Milk" }, { name: "Bread" }] })],
    },
  ]),
  "widgets/look-plain": plain,
  "screens/look-hall": hall(),
  "widgets/look-ready": ready,
  "screens/look-shelf": screen("Shelf", "sidegrid/classic", [
    { id: "main", title: "Main", cards: [card("mine", "mine/look-ready", [0, 0, 4, 6], { way: "graph" })] },
  ]),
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
const READY = "builder/mine/look-ready/look-shelf/mine";
/** Unfolds a line of a list on the right. */
async function unfold(p, group, title) {
  const line = p
    .getByRole("region", { name: group, exact: true })
    .getByRole("button", { name: new RegExp(`^${title}`) })
    .first();
  await line.click();
  await line.scrollIntoViewIfNeeded();
}
/** The line that is unfolded stands at the top. */
const atTop = (group) => (p) =>
  p
    .getByRole("region", { name: group, exact: true })
    .locator("li:has(> div > [aria-expanded=true])")
    .first()
    .evaluate((line) => line.scrollIntoView({ block: "start" }));
/** The button that adds one more, and what is under it. */
const end = (name) => (p) => button(p, name).evaluate((node) => node.scrollIntoView({ block: "center" }));
const setting = (title) => ({ act: (p) => unfold(p, "Its settings", title), open: atTop("Its settings") });

/** Its file, with something typed in it. */
const openFile = (p) => button(p, "As text").click();
const typed = (label, change) => async (p) => {
  await openFile(p);
  const field = p.getByLabel(label);
  await field.waitFor();
  await field.fill(change(await field.inputValue()));
};
const FILE = "The widget's file";
const saidToBeSaved = (p, id) =>
  p.route(`**/api/files/widgets/${id}`, (route) =>
    route.request().method() === "PUT"
      ? route.fulfill({ json: { version: "made-up", findings: [] } })
      : route.continue(),
  );

const question = (p) => p.getByRole("dialog");
const toDelete = async (p) => {
  await button(p, "Remove How it says the rest").click();
  await question(p).waitFor();
};

export const states = [
  {
    ...{ name: "menu", at: "builder/mine/look-built/look-bench/own", ...usual, act: undefined },
    open: (p) => button(p, "File").click(),
  },
  { name: "usual", files, before, at: from, ...usual },
  { name: "gauge", at: from, ...usual, act: pick(/^Gauge/) },
  { name: "text", at: "builder/mine/look-built/look-bench/own", ...usual, act: pick(/^Text .* now/) },
  { name: "graph", at: "builder/mine/look-built/look-bench/own", ...usual, act: pick(/^Graph/) },
  { name: "hidden", at: "builder/mine/look-built/look-bench/own", ...usual, act: pick(/^Text Hot/) },
  { name: "of-a-list", at: "builder/sidegrid/drives/look-bench/fans", ...usual, act: pick(/^Bar/) },
  { name: "clock", at: "builder/sidegrid/clock", ...usual, act: pick(/^Text/) },
  {
    name: "tied",
    at: "builder/mine/look-tied",
    files: { "widgets/look-tied": plain },
    ...usual,
    async act(p) {
      await pick(/^Text/)(p);
      const tie = button(p, "Let each card choose this: Text");
      // The second window finds it done.
      if ((await tie.count()) > 0) await tie.click();
      await p.getByText("By its setting “Text”").waitFor();
    },
  },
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
  {
    name: "add",
    at: from,
    ...usual,
    async act(p) {
      await pick(/^Gauge/)(p);
      await p.keyboard.press("Insert");
      await p.getByRole("dialog").locator("button .host").nth(9).waitFor();
    },
  },
  {
    name: "drag",
    at: "builder/mine/look-built/look-bench/own",
    until: usual.until,
    act: drawn,
    // Given up when the window gets another size: let go, the part would lie there.
    async open(p) {
      await p.keyboard.press("Escape");
      await p.mouse.up();
      // It is drawn anew in the new size, with the same words in it.
      await p.evaluate(() => {
        window.drawn = undefined;
      });
      await drawn(p);
      const frame = p.locator('[data-size-of="page"]');
      const [own, to] = await Promise.all(
        ["view/col/1/row/0", "view/col/0"].map((at) => frame.locator(`[data-at="${at}"]`).first().boundingBox()),
      );
      await p.mouse.move(own.x + 8, own.y + own.height / 2);
      await p.mouse.down();
      await p.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 5 });
      await p.mouse.move(to.x + to.width - 12, to.y + to.height / 2, { steps: 5 });
    },
  },
  { name: "ready", at: READY, ...usual },
  { name: "setting-choice", at: READY, ...usual, ...setting("How it says the rest") },
  { name: "setting-list", at: READY, ...usual, ...setting("Lines") },
  { name: "setting-value", at: READY, ...usual, ...setting("What the gauge shows") },
  {
    name: "presets",
    at: READY,
    ...usual,
    act: (p) => unfold(p, "Its presets", "Calm"),
    open: (p) => p.getByRole("button", { name: "Try it" }).scrollIntoViewIfNeeded(),
  },
  { name: "delete-setting", at: READY, ...usual, act: (p) => button(p, "Remove How it says the rest").click() },
  {
    name: "arrangement",
    at: READY,
    ...usual,
    async act(p) {
      await button(p, "Show").nth(1).click();
      await unfold(p, "Arrangements", "Low");
    },
  },
  {
    name: "field-used",
    at: "builder/mine/look-lines/look-shop/list",
    ...usual,
    async act(p) {
      await unfold(p, "Its settings", "Lines");
      await button(p, "Remove Name").click();
      await button(p, "Take it out").click();
      await question(p).getByRole("alert").waitFor();
    },
  },
  {
    name: "delete-away",
    at: READY,
    ...usual,
    async act(p) {
      await toDelete(p);
      await p.route("**/api/files/**", (route) => route.abort());
      await button(p, "Delete it").click();
      await question(p).getByRole("alert").waitFor();
    },
  },
  {
    name: "delete-refused",
    at: READY,
    ...usual,
    async act(p) {
      await toDelete(p);
      const error = { code: "busy", say: "Another program holds the file. Try again in a moment.", findings: [] };
      await p.route("**/api/files/screens/look-shelf", (route) =>
        route.request().method() === "PUT" ? route.fulfill({ status: 503, json: { error } }) : route.continue(),
      );
      await button(p, "Delete it").click();
      await question(p).getByRole("alert").waitFor();
    },
  },
  {
    name: "undo-asks",
    at: "builder/mine/look-plain/look-hall/greeting",
    ...usual,
    // The card has chosen what is made here only now.
    answers: {
      "/api/parts": (parts) => ({
        ...parts,
        screens: parts.screens.map((one) =>
          one.name === "mine/look-hall" ? { ...one, doc: hall({ "text-text": "Good morning" }) } : one,
        ),
      }),
    },
    async act(p) {
      // It is only said to be saved, so it can be made again for the next picture.
      await saidToBeSaved(p, "look-plain");
      await pick(/^Text/)(p);
      await button(p, "Let each card choose this: Text").click();
      await button(p, "Undo (Ctrl+Z)").click();
      await question(p).waitFor();
    },
  },
  { name: "full-arrangements", at: "builder/mine/look-full", ...usual, open: end("Add an arrangement") },
  { name: "full-settings", at: "builder/mine/look-full", ...usual, open: end("Add a setting") },
  { name: "full-presets", at: "builder/mine/look-full", ...usual, open: end("Make a preset") },
  { name: "idle", at: "builder/sidegrid/now-playing", ...usual },
  {
    name: "one-size",
    at: READY,
    ...usual,
    act: (p) =>
      p
        .getByRole("treeitem", { name: /^Gauge/ })
        .first()
        .click(),
    // Only a small window has so little room.
    async open(p) {
      if (p.viewportSize().width <= 960) await p.getByRole("radio", { name: "Smallest" }).click();
    },
  },
  {
    name: "arrangement-setting",
    at: READY,
    ...usual,
    act: (p) => button(p, "Add an arrangement").click(),
    async open(p) {
      await question(p).getByRole("button", { name: "Choose a value" }).click();
      await p.getByRole("listbox", { name: "Values" }).getByRole("option").first().waitFor();
    },
  },
  { name: "add-arrangement", at: READY, ...usual, act: (p) => button(p, "Add an arrangement").click() },
  {
    name: "not-shown",
    at: READY,
    ...usual,
    act: (p) =>
      p
        .getByRole("treeitem", { name: /^Value/ })
        .last()
        .click(),
  },
  {
    name: "new",
    at: "builder/new",
    until: (p) => p.getByRole("radio", { name: /^A gauge/ }),
    open: (p) => p.getByText("Play or pause").waitFor(),
  },
  { name: "file", at: "builder/mine/look-built/look-bench/own", ...usual, act: openFile },
  { name: "file-of-others", at: "builder/sidegrid/strip/look-bench/strip", ...usual, act: openFile },
  {
    name: "file-wrong",
    at: "builder/mine/look-plain",
    ...usual,
    act: typed(FILE, (text) => text.replace('"Hello"', '"Hello" "there"')),
    open: (p) => p.getByRole("list", { name: "Mistakes" }).waitFor(),
  },
  {
    name: "file-clash",
    at: "builder/mine/look-plain",
    ...usual,
    async act(p) {
      // It is only said to be saved, so it can be changed again for the next picture.
      await saidToBeSaved(p, "look-plain");
      await typed(FILE, (text) => text.replace('"Hello"', '"Good morning"'))(p);
      // The parts are beside it: what is changed there is changed under what is typed.
      await pick(/^Text/)(p);
      await p.keyboard.press("Delete");
      await button(p, "Save the text").click();
      await button(p, "Save mine over it").waitFor();
      await button(p, "Undo (Ctrl+Z)").hover();
    },
  },
  {
    name: "file-not-saved",
    at: "builder/mine/look-plain",
    ...usual,
    async act(p) {
      await typed(FILE, (text) => text.replace('"Hello"', '"Good morning"'))(p);
      await openFile(p);
    },
  },
  {
    name: "file-part",
    at: "builder/mine/look-built",
    ...usual,
    async act(p) {
      await pick(/^Gauge/)(p);
      await openFile(p);
    },
  },
  { name: "file-script", at: "builder/mine/drawn", ...usual, act: openFile },
  {
    name: "file-script-wrong",
    at: "builder/mine/drawn",
    ...usual,
    act: typed("The widget's script", (text) => text.replace("});", "}")),
    open: (p) => p.getByRole("list", { name: "Mistakes" }).waitFor(),
  },
  {
    name: "nothing",
    at: "builder/sidegrid/now-playing",
    ...usual,
    act: (p) => p.getByRole("region", { name: "When there is nothing" }).getByRole("textbox").first().focus(),
    open: (p) => p.getByRole("region", { name: "When there is nothing" }).scrollIntoViewIfNeeded(),
  },
  {
    name: "condition-choice",
    at: READY,
    ...usual,
    act: pick(/^Text/),
    open: (p) => p.getByLabel("Word", { exact: true }).scrollIntoViewIfNeeded(),
  },
  {
    name: "add-pictures",
    at: from,
    ...usual,
    async act(p) {
      await pick(/^Gauge/)(p);
      await p.keyboard.press("Insert");
      await p.getByRole("dialog").locator("button .host").nth(9).waitFor();
    },
    open: (p) =>
      p
        .getByRole("dialog")
        .getByRole("button", { name: /Weather picture/ })
        .scrollIntoViewIfNeeded(),
  },
  { name: "gone", at: "builder/acme.rack/rack", until: (p) => p.getByText("This widget isn't there") },
  {
    name: "waiting",
    at: from,
    answers: { "/api/parts": "gone" },
    until: (p) => p.getByRole("heading", { name: "Change a widget" }),
  },
];
