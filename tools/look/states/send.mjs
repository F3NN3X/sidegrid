// Sending something of the user's own to Themely: each step of it, and what was sent under Marketplace › Yours.
import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { button, LONG } from "../made-up.mjs";

const NAME = "mine/look-sent";
const PICTURE = "docs/help/pictures/theme.png";
const widget = {
  format: 1,
  title: "Load tile",
  icon: "cpu",
  view: { col: [{ text: "Processor" }, { gauge: "cpu.load", grow: 1 }] },
};
const now = { state: "in", publisher: "acme" };
const about = {
  short: "load-tile",
  title: "Load tile",
  about: "How busy the processor is.",
  license: "",
  credits: [],
  version: "1.0.0",
  author: "acme",
  fixed: false,
};
const sent = (id, title, state, more) => ({
  id: `acme.${id}`,
  title,
  version: "1.2.0",
  at: Date.UTC(2027, 0, 10, 12),
  state,
  edit: "https://themely.dev/author/products/1/edit",
  ...more,
});
const page = "https://themely.dev/product/load-tile";
const look = {
  look: "a",
  id: "acme.load-tile",
  title: "Load tile",
  version: "1.2.0",
  author: "acme",
  bytes: 48_000,
  inside: [{ say: "Your widget “Load tile”, with its script" }],
  left: [{ say: "Addresses", more: "On the widget “Load tile”." }],
  own: [],
  drawn: {
    ...{ key: "a", id: "acme.load-tile", title: "Load tile", version: "1.2.0", publisher: "acme", themes: [] },
    widgets: [{ name: "acme.load-tile/load-tile", doc: widget }],
  },
  may: [{ say: "Runs its own code, shut in." }],
  findings: [],
  stops: false,
  others: false,
  costs: [],
  goes: "itself",
  before: "1.1.0",
  more: [],
};
const answers = {
  "/api/send": now,
  "/api/send/about": about,
  "/api/send/look": look,
  "/api/send/a": sent("load-tile", "Load tile", "checking"),
};
const until = (p) => button(p, "File");
const open = async (p) => {
  await button(p, "File").click();
  await p.getByRole("menuitem", { name: "Send to Themely…" }).click();
  await p
    .getByRole("dialog")
    .getByText(/code|publisher|Description/)
    .first()
    .waitFor();
};
const at = `builder/${NAME}`;
const signIn = (name, who) => ({ name, at, until, act: open, answers: { ...answers, "/api/send": who } });
const toLook = async (p) => {
  await open(p);
  await button(p, "Next").click();
  await p.getByRole("region", { name: "What happens then" }).scrollIntoViewIfNeeded();
};
const looked = (name, more, act = toLook) => ({
  name,
  at,
  until,
  act,
  answers: { ...answers, "/api/send/look": { ...look, ...more } },
});
const choices = [
  { id: "alert hot", kind: "alert", say: "Too hot", goes: false },
  {
    id: "picture mine/holiday.png",
    kind: "picture",
    say: "holiday.png",
    goes: false,
    from: "/api/library/holiday.png",
  },
  {
    id: "picture themes mine/night images/wall-brick.png",
    kind: "picture",
    say: "wall-brick.png",
    more: "the theme “Night”, where it keeps its name wall-brick.png",
    goes: false,
    from: "/api/library/holiday.png",
  },
  { id: "touch media.play", kind: "touch", say: "Play or pause", more: "Main › Now playing", goes: false },
  {
    id: 'touch openrgb.brightness {"value":30}',
    kind: "touch",
    say: "Set the brightness of lights: value 30",
    more: "the widget “Load tile”",
    goes: false,
  },
  {
    id: "web a",
    kind: "web",
    say: "https://www.example.com/radar",
    more: "Main › Web page, Travel › Web page",
    goes: false,
  },
];
const texts = [
  { say: "Emma's room", more: "Main › Picture" },
  { say: LONG, more: "Main" },
  { say: "Main" },
  { say: "#4711", more: "the widget “Load tile”" },
];
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1920, height: 480 },
  grid: { columns: 2, rows: 1, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "main",
      title: "Main",
      cards: [
        { id: "a", widget: "acme.desk/load", at: [0, 0, 1, 1] },
        { id: "b", widget: "sidegrid/clock", at: [1, 0, 1, 1] },
      ],
    },
  ],
};
/** Of a screen: what its author can say yes to, and every text on it. */
const screenLooked = (name, more, act) =>
  looked(
    name,
    {
      ...{ choices, texts, others: true, may: [], left: [{ say: "Addresses", more: "On Main › Web page." }] },
      inside: [
        { say: "The screen “Desk” with 2 widgets", more: "Everybody sees it is called desk in the file." },
        {
          say: "Your widget “Load tile”, with its script",
          more: "Everybody sees it is called load-tile in the file. Read its script yourself: Sidegrid doesn't list the texts in it.",
        },
      ],
      drawn: {
        ...look.drawn,
        widgets: [{ name: "acme.desk/load", doc: widget }],
        screens: [{ name: "acme.desk/desk", doc: screen }],
      },
      ...more,
    },
    act,
  );
const list = (name, all, who = now) => ({
  name,
  at: "marketplace/yours",
  until: (p) => p.getByRole("heading", { name: "Yours" }),
  answers: { "/api/send": who, "/api/sent": { sent: all } },
});

export const states = [
  {
    ...signIn("out", { state: "out" }),
    before: (folder) => {
      const own = join(folder, "mine/widgets/look-sent");
      mkdirSync(own, { recursive: true });
      writeFileSync(join(own, "widget.json"), JSON.stringify(widget));
      mkdirSync(join(folder, "mine/files"), { recursive: true });
      copyFileSync(PICTURE, join(folder, "mine/files/holiday.png"));
    },
  },
  signIn("code", {
    state: "out",
    signIn: { code: "BCDF-7GHJ", page: "https://themely.dev/device", until: Date.UTC(2027, 0, 10, 12) },
  }),
  signIn("no-publisher", {
    state: "in",
    missing: "publisher",
    page: "https://themely.dev/author/settings/packages",
  }),
  { name: "about", at, until, act: open, answers },
  {
    name: "about-next",
    at,
    until,
    act: open,
    answers: {
      ...answers,
      "/api/send/about": {
        ...about,
        ...{ id: "acme.load-tile", title: LONG, license: "Apache-2.0", version: "1.3.0" },
        credits: ["Barlow, OFL-1.1. Copyright 2017 The Barlow Project Authors"],
        last: sent("load-tile", "Load tile", "live", { page }),
      },
    },
  },
  looked("look-itself", {}),
  {
    name: "about-asks",
    at,
    until,
    answers: {
      ...answers,
      "/api/send/look": {
        refuses: {
          code: "send-next",
          say: "acme.load-tile is already on Themely, as version 1.1.0. Is this its next version? Whoever has it gets this in its place.",
        },
      },
    },
    act: async (p) => {
      await open(p);
      await button(p, "Next").click();
      await p.getByRole("alert").waitFor();
    },
  },
  looked("look-may", { goes: "unknown", because: "unpublished", before: undefined }),
  looked("look-folder", {
    code: true,
    drawn: undefined,
    left: [],
    files: ["README.md", "plugin/main.js", "plugin/plugin.json", "sidegrid.json", "widgets/box/widget.json"],
    own: [
      { say: "An address", more: "plugin/main.js, lines 3, 12" },
      { say: "What looks like a key or a password", more: "README.md, line 8" },
      { say: "An address", more: "What's new" },
    ],
  }),
  looked("look-more", { goes: "unknown", because: "more", more: look.may, others: true, costs: ["Holo"] }),
  screenLooked("look-screen", {}),
  screenLooked("look-screen-ticked", {}, async (p) => {
    await toLook(p);
    await p.getByRole("checkbox", { name: /holiday/ }).check();
    await p.getByLabel("Who made holiday.png").scrollIntoViewIfNeeded();
  }),
  // A widget with one button, whose touch isn't ticked.
  looked("look-waits", {
    waits: true,
    choices: choices.filter(({ kind }) => kind === "touch"),
    texts: [
      { say: "emma-s-room", more: "the widget “Load tile”" },
      { say: "Door: 4711", more: "the widget “Load tile”" },
    ],
  }),
  looked("look-pulled", { goes: "unknown", because: "pulled", before: undefined }),
  looked("look-reworded", { goes: "unknown", because: "reworded" }),
  looked("look-stops", {
    findings: [
      { level: "warning", at: "themes/blue/theme.json: colors.text", problem: "Hard to read", fix: "make it lighter" },
    ],
    stops: true,
    goes: "unknown",
    because: "first",
  }),
  looked("sent", {}, async (p) => {
    await toLook(p);
    await button(p, "Send and publish").click();
  }),
  list("yours", [
    sent("load-tile", "Load tile", "live", { page }),
    sent("heat", "Heat", "person"),
    sent("steel", LONG, "refused", {
      why: "The title is somebody else's name. Choose another one, and send it again.",
    }),
    sent("glass", "Glass", "accepted"),
    sent("rain", "Rain", "unknown"),
    sent("tide", "Tide", "lost"),
  ]),
  list("yours-out", [sent("heat", "Heat", "checking")], { state: "out" }),
  list("yours-none", []),
];
