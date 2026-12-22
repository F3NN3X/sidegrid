import { button, LONG, range, text } from "../made-up.mjs";

const may = [
  { say: "Reads your sensors." },
  { say: "Asks box.example for its state.", more: "GET https://box.example/state" },
];
const installed = (id, title, more = {}) => ({
  id,
  title,
  version: "1.2.0",
  author: "acme",
  state: "ok",
  kept: false,
  may,
  ...more,
});
const packages = [
  installed("acme.box", "Box"),
  installed("acme.tile", "Tile", { may: [] }),
  installed("acme.wall", "Wall", {
    state: "changed",
    say: "Its files were changed. It isn't used until you look at it.",
  }),
];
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
  others: [],
  before: { version: "1.2.0", author: "someone else" },
  kept: { delete: false, title: "Box", author: "someone else" },
};

export const states = [
  { name: "empty", until: text("Nothing is installed yet") },
  {
    name: "usual",
    answers: { "/api/packages": { packages } },
    until: text("Wall"),
    act: async (p) => {
      await p.getByText("What it does").first().click();
      await button(p.getByRole("row", { name: "Tile" }), "Remove Tile").click();
    },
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
    name: "error",
    until: text("Nothing is installed yet"),
    act: async (p) => {
      await p.getByLabel("Folder of a package").fill("C:\\made\\nothing");
      await button(p, "Look").click();
      await p.getByRole("alert").waitFor();
    },
  },
];
