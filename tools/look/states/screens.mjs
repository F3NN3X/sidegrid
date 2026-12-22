import { button, LONG, range, text } from "../made-up.mjs";

const page = (title) => ({ id: "one", title });
const display = (id, title, connections = 1, more = {}) => {
  const pages = [page("Main")];
  return { id, title, paired: true, connections, screen: "mine/desk", page: "one", pages, locked: false, ...more };
};
const displays = [
  display("desk", "Desk panel"),
  display("kitchen", "Kitchen tablet", 0),
  display("hall", "Hall", 0, { paired: false }),
];
const remotes = { remotes: [{ id: "phone", title: "Phone", since: "2026-01-31T18:30:00Z" }] };
const documentOf = (list) => ({
  format: 1,
  // The one of the kitchen was deleted since.
  displays: list.map(({ id, title }) => ({ id, title, screen: id === "kitchen" ? "mine/old" : "mine/desk" })),
});
const screens = { files: [{ id: "desk", title: "Desk", version: "1", changed: "2026-01-31T18:30:00Z" }] };
const many = range(40).map((i) => display(`d${i}`, i % 5 ? `Display ${i + 1}` : `${LONG} ${i}`, i % 3));

export const states = [
  { name: "empty", until: text("No display yet") },
  {
    name: "usual",
    answers: {
      "/api/displays": { displays },
      "/api/remotes": remotes,
      "/api/files/displays": documentOf(displays),
      "/api/files/screens": screens,
    },
    until: text("Desk panel"),
  },
  {
    name: "much",
    answers: {
      "/api/displays": { displays: many },
      "/api/files/displays": documentOf(many),
      "/api/files/screens": screens,
    },
    until: text("Display 2"),
  },
  {
    name: "wrong-code",
    until: text("No display yet"),
    act: async (p) => {
      await button(p, "Add a display").click();
      await p.getByLabel("Code").fill("bcdfgh");
      await button(p, "Let in").click();
      await p.getByRole("alert").waitFor();
    },
  },
  {
    name: "gone",
    answers: { "/api/displays": "gone" },
    until: text("Waiting for Sidegrid. The studio opens in its app."),
  },
];
