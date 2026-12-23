import { button, LONG, range, text } from "../made-up.mjs";

const may = [
  { say: "Reads your sensors." },
  { say: "Asks box.example for its state.", more: "GET https://box.example/state" },
];
const one = (title) => ({ id: title.toLowerCase().replace(/[^a-z]+/g, "-"), title });
const inside = ({ plugin = false, widgets = [], themes = [], screens = [] }) => ({
  plugin,
  widgets: widgets.map(one),
  themes: themes.map(one),
  screens: screens.map(one),
});
const installed = (id, title, more = {}) => ({
  id,
  title,
  version: "1.2.0",
  author: "acme",
  state: "ok",
  kept: false,
  may,
  shared: false,
  needs: [],
  inside: inside({ widgets: ["Box", "Box, small"] }),
  ...more,
});
const packages = [
  installed("acme.box", "Box", { inside: inside({ plugin: true, widgets: ["Box", "Box, small"], themes: ["Steel"] }) }),
  installed("acme.tile", "Tile", { may: [] }),
  installed("acme.wall", "Wall", {
    state: "changed",
    say: "Its files were changed. It isn't used until you look at it.",
    needs: [{ id: "acme.box", title: "Box", version: "1.0.0", state: "ok" }],
  }),
  installed("acme.rack", "Rack", {
    inside: inside({ screens: ["Rack", "Rack, upright"], widgets: range(9).map((i) => `Shelf ${i + 1}`) }),
    needs: [
      { id: "acme.nas", title: "acme.nas", version: "2.0.0", state: "missing" },
      { id: "acme.box", title: "Box", version: "1.4.0", state: "older" },
    ],
  }),
  installed("shared.garden-1a2b3c4d", "Garden", {
    author: "Somebody",
    version: "1.0.0",
    may: [],
    shared: true,
    inside: inside({ screens: ["Garden"] }),
  }),
];
const uses = {
  uses: [
    { kind: "screens", id: "desk", title: "Desk", pages: ["Main", "Music"] },
    { kind: "widgets", id: "own", title: "Own box" },
  ],
  unsure: [],
};
const offer = {
  offer: "one",
  id: "acme.box",
  title: "Box",
  version: "1.3.0",
  author: "acme",
  about: "Shows how the box is doing.",
  ask: "hold",
  code: true,
  asks: may,
  inside: inside({ plugin: true, widgets: ["Box", "Box, small"] }),
  others: [],
  before: { version: "1.2.0", author: "someone else" },
  kept: { delete: false, title: "Box", author: "someone else" },
};

/** From Themely, with what it needs. */
const signed = {
  ...offer,
  id: "acme.hall",
  title: "Hall",
  ask: "yes",
  signed: true,
  publisher: "acme",
  code: false,
  moves: true,
  before: undefined,
  kept: undefined,
  inside: inside({ screens: ["Hall"] }),
  needed: [
    { id: "acme.box", title: "Box", version: "1.4.0", author: "acme", publisher: "acme", moves: false, asks: may },
    {
      id: "acme.tile",
      title: "Tile",
      version: "1.3.0",
      author: "acme",
      publisher: "acme",
      moves: false,
      asks: [may[0]],
      before: { version: "1.4.0", author: "someone else", older: true },
      leaves: ["Hall"],
      kept: { title: "Tile", author: "someone else", delete: true },
    },
  ],
};

export const states = [
  { name: "empty", answers: { "/api/packages": { packages: [] } }, until: text("Nothing is installed yet") },
  {
    name: "usual",
    answers: {
      "/api/packages": { packages },
      "/api/packages/acme.box/uses": uses,
      "/api/packages/acme.tile/uses": uses,
    },
    until: text("Wall"),
    act: async (p) => {
      await p.getByText("What it may do").first().click();
      await p.getByText("What uses it").first().click();
      await button(p.getByRole("row", { name: "Tile" }), "Remove Tile").click();
    },
  },
  { name: "asked", at: "marketplace/acme.rack", answers: { "/api/packages": { packages } }, until: text("Rack") },
  {
    name: "shared",
    at: "marketplace/shared.garden-1a2b3c4d",
    answers: { "/api/packages": { packages } },
    until: text("Rack"),
  },
  {
    name: "asked-missing",
    at: "marketplace/acme.nas",
    answers: { "/api/packages": { packages } },
    until: text("Rack"),
  },
  {
    name: "much",
    answers: {
      "/api/packages": {
        packages: range(40).map((i) => installed(`acme.p${i}`, i % 7 ? `Package ${i}` : `${LONG} ${i}`)),
      },
    },
    until: text("Package 1"),
  },
  {
    name: "question",
    answers: { "/api/packages": { packages }, "/api/package-folder": offer },
    until: text("Wall"),
    act: async (p) => {
      await p.getByLabel("Folder of a package").fill("C:\\made\\acme.box");
      await button(p, "Look").click();
      await button(p, "Hold to replace").waitFor();
    },
  },
  {
    name: "signed",
    answers: { "/api/packages": { packages }, "/api/package-folder": signed },
    until: text("Wall"),
    act: async (p) => {
      await p.getByLabel("Folder of a package").fill("C:\\made\\acme.wall");
      await button(p, "Look").click();
      await button(p, "Install").waitFor();
    },
  },
  {
    name: "error",
    answers: { "/api/packages": { packages: [] } },
    until: text("Nothing is installed yet"),
    act: async (p) => {
      await p.getByLabel("Folder of a package").fill("C:\\made\\nothing");
      await button(p, "Look").click();
      await p.getByRole("alert").waitFor();
    },
  },
];
