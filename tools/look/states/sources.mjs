import { button, LONG, range, text } from "../made-up.mjs";

const OFF = { fields: {}, secrets: [], version: "1" };
const connections = [
  { ...OFF, id: "obs-studio", title: "OBS Studio", for: "obs", state: "ok", address: "http://127.0.0.1:4455" },
  { ...OFF, id: "work", title: "Work", for: "calendar", state: "key", say: "Enter the link again." },
  { ...OFF, id: "youtube", title: "YouTube", for: "youtube", state: "wrong", say: "YouTube doesn't answer." },
  { ...OFF, id: "steam", title: "Steam", for: "steam", state: "off" },
];

const deck = { ...OFF, id: "deck", title: "Stream Deck", for: "deck", state: "ok" };
const keys = (count) =>
  range(count).map((i) => ({ id: String(i), title: i % 3 ? null : `Scene ${i + 1}`, picture: null }));
/** What the live connection says at once, and then it ends. */
const values = {
  "deck.decks": [
    { id: "one", name: "Sidegrid 1", columns: 5, rows: 3, state: "ready" },
    { id: "two", name: LONG.slice(0, 40), columns: 8, rows: 2, state: "away" },
  ],
  "deck.one.keys": keys(15),
  "deck.two.keys": keys(16),
};
const live = [
  ["open", { connection: "made-up", version: 1, every: 10_000 }],
  ["values", { at: 0, full: true, set: values }],
]
  .map(([event, data]) => `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`)
  .join("");

export const states = [
  { name: "empty", until: text("Can be connected") },
  {
    name: "usual",
    answers: { "/api/connections": { connections } },
    until: text("Work"),
    act: async (p) => {
      await button(p.getByRole("row", { name: "OBS Studio" }), "Change OBS Studio").click();
      await p.getByRole("form").waitFor();
    },
  },
  {
    name: "remove",
    answers: { "/api/connections": { connections } },
    until: text("Work"),
    act: async (p) => {
      await button(p.getByRole("row", { name: "Steam" }), "Change Steam").click();
      await button(p.getByRole("form"), "Remove").click();
    },
  },
  {
    name: "much",
    answers: {
      "/api/connections": {
        connections: range(40).map((i) => ({
          ...connections[i % 4],
          id: `c${i}`,
          title: i % 6 ? `Connection ${i}` : `${LONG} ${i}`,
        })),
      },
    },
    until: text("Connection 1"),
  },
  {
    name: "sign-in",
    until: text("Can be connected"),
    act: async (p) => {
      await button(p.getByRole("row", { name: "YouTube" }), "Add YouTube").click();
      await button(p.getByRole("form"), "Sign in").click();
      await p.getByRole("form").getByRole("alert").waitFor();
    },
  },
  {
    name: "agents",
    at: "sources/agents",
    until: text("Show the lines"),
    act: async (p) => {
      await button(p, "Show the lines").click();
      await p.getByRole("article").first().waitFor();
    },
  },
  { name: "values", at: "sources/values", until: text("CPU 1 temperature") },
  {
    name: "no-values",
    at: "sources/values",
    answers: { "/api/live": "gone" },
    until: text("No values yet"),
  },
  {
    name: "decks",
    answers: { "/api/connections": { connections: [deck] }, "/api/live": { events: live } },
    until: (p) => p.getByRole("form", { name: "Sidegrid 1" }),
    act: async (p) => {
      await button(p, "Change Stream Deck").click();
      await p.getByRole("form", { name: "Stream Deck" }).waitFor();
      await button(p.getByRole("form", { name: "Sidegrid 1" }), "Forget").click();
    },
  },
  {
    name: "leave",
    until: text("Can be connected"),
    act: async (p) => {
      await button(p, "Add OBS Studio").click();
      await p.getByLabel("Address").fill("http://127.0.0.1:4456");
      await button(p, "Add Steam").click();
      await p.getByRole("dialog").waitFor();
    },
  },
];
