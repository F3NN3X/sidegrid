// Shared parts: under Widgets, in a widget that has one, made of a part, and changed by itself.
import { button, LONG } from "../made-up.mjs";

const tile = {
  format: 1,
  title: "Load tile",
  icon: "chart",
  takes: [
    { id: "value", title: "Value", type: "value", default: "cpu.load" },
    { id: "label", title: "Label", type: "text", default: "CPU" },
    { id: "colour", title: "What the colour says", type: "value" },
  ],
  view: {
    col: [
      { row: [{ text: "{take.label}", grow: 1 }, { lamp: "take.colour" }], align: "center" },
      { gauge: "take.value", grow: 1 },
      { text: "Now", style: "label" },
    ],
    gap: 6,
  },
};
const size = { min: { width: 140, height: 120 }, usual: { width: 420, height: 220 } };
const own = (title, view, more) => ({ format: 1, title, icon: "cpu", size, ...more, view });
const place = (value, label) => ({ piece: "look-tile", with: { value, label, colour: value }, grow: 1 });
const files = {
  "pieces/look-tile": tile,
  "pieces/look-long": { format: 1, title: LONG.slice(0, 60), view: { stat: "cpu.load" } },
  "widgets/look-both": own("Both loads", {
    col: [{ heading: "Load" }, { row: [place("cpu.load", "CPU"), place("gpu.load", "GPU")], grow: 1, gap: 12 }],
  }),
  "widgets/look-one": own("One load", place("cpu.temp", "Temperature")),
  "widgets/look-make": own(
    "To be shared",
    {
      col: [
        { heading: "Load" },
        { gauge: "{set.which}", grow: 1, label: "Now" },
        { text: "{cpu.temp} of {cpu.power}", if: { value: "my.open", is: true } },
      ],
    },
    {
      settings: [{ id: "which", type: "value", title: "Which", default: "cpu.load", only: ["number"] }],
      my: { open: true },
    },
  ),
};

const until = (p) => p.locator("main figure");
/** All sizes are drawn. */
const open = (p) =>
  p.waitForFunction(() => {
    const hosts = [...document.querySelectorAll("main [inert] .host")];
    return hosts.length > 1 && hosts.every((host) => host.shadowRoot?.querySelector(".body"));
  });
const usual = { until, open };
const pick = (name) => (p) => p.getByRole("tree").getByRole("treeitem", { name }).first().click();
const BOTH = "builder/mine/look-both";
const MAKE = "builder/mine/look-make";
const list = {
  at: "widgets/shared-parts",
  until: (p) => p.getByRole("list", { name: "Shared parts" }),
  open: (p) => p.getByRole("list", { name: "Shared parts" }).locator(".host").nth(1).waitFor(),
};
const make = (name) => async (p) => {
  await pick(name)(p);
  await button(p, "Make shared part…").click();
};

export const states = [
  { name: "list", files, ...list },
  { name: "delete", ...list, act: (p) => button(p, "Delete Load tile").click() },
  {
    name: "none",
    ...list,
    answers: { "/api/parts": (all) => ({ ...all, pieces: [] }) },
    until: (p) => p.getByText("No shared parts"),
    open: undefined,
  },
  { name: "in-widget", at: BOTH, ...usual, act: pick(/^Shared part/) },
  {
    name: "missing",
    at: BOTH,
    ...usual,
    answers: { "/api/parts": (all) => ({ ...all, pieces: [] }) },
    act: pick(/^Shared part/),
  },
  {
    name: "add",
    at: BOTH,
    ...usual,
    async act(p) {
      await p.keyboard.press("Insert");
      await p.getByRole("group", { name: "Shared parts" }).locator(".host").nth(1).waitFor();
    },
  },
  { name: "make", at: MAKE, ...usual, act: make(/^Gauge/) },
  { name: "make-not", at: MAKE, ...usual, act: make(/^Column/) },
  { name: "edit", at: "builder/shared/look-tile/look-both", ...usual },
  { name: "edit-part", at: "builder/shared/look-tile/look-both", ...usual, act: pick(/^Text Now/) },
  {
    // Two widgets have their own, and one no longer takes it.
    name: "edit-same",
    at: "builder/shared/look-tile/look-both",
    ...usual,
    answers: {
      "/api/check/widgets/look-one": {
        findings: [
          {
            level: "error",
            rule: "Meaning",
            file: "",
            at: "view",
            problem: "cpu.name is a text, and a gauge needs a number",
            fix: "",
          },
        ],
      },
    },
    act: async (p) => {
      await p.getByText("It no longer fits everywhere").waitFor();
      await button(p, "Same in all widgets: Label").click();
    },
  },
  { name: "edit-take", at: "builder/shared/look-tile", ...usual, act: pick(/^Gauge/) },
];
