// The panel on the right in Edit: the settings of a card, or of the page.
import { button, LONG, text } from "../made-up.mjs";

const card = (id, at, more) => ({ id, widget: `sidegrid/${id}`, at, ...more });
const page = (id, cards) => ({ id, title: id.charAt(0).toUpperCase() + id.slice(1), icon: "home", cards });
const values = {
  "cpu.load": { label: "Processor", unit: "pct", decimals: 1, min: 10, levels: { warning: 60, danger: 90 } },
};
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1920, height: 720 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    page("strip", [card("strip", [0, 0, 12, 2])]),
    page("value", [card("value", [0, 0, 3, 4], { settings: { style: "graph", minutes: 30 } })]),
    page("values", [card("values", [0, 0, 5, 5])]),
    page("mix", [card("mix", [0, 0, 6, 8])]),
    page("forecast", [card("forecast", [0, 0, 4, 6])]),
    page("glance", [card("glance", [0, 0, 12, 2])]),
    page("system", [card("system", [0, 0, 6, 7])]),
    page("buttons", [card("buttons", [0, 0, 6, 4])]),
    page("full", [
      card("value", [0, 0, 3, 4], {
        id: "full",
        title: `${LONG}.`,
        icon: { letters: "PC" },
        colors: { accent: "#e0569b", text: "#f3e9d2", ok: "#35c26b" },
        surface: "plain",
        opacity: 60,
        scale: 1.2,
        values,
      }),
    ]),
    page("gone", [
      { id: "gone", widget: "somebody.weather/radar", at: [0, 0, 4, 6], settings: { place: "Oslo" } },
      card("clock", [4, 0, 3, 4]),
    ]),
    page("empty", []),
  ],
};

const label = (p) => p.getByRole("complementary", { name: "Details" });
/** The looks are drawn one after the other, and get their first values after that. */
const drawn = async (p) => {
  await p.waitForFunction(() =>
    [...document.querySelectorAll("[role=radiogroup] [aria-hidden=true]")].every((one) => one.firstElementChild),
  );
  await p.waitForTimeout(400);
};
const choose = async (p) => {
  await p.locator("[data-card]").first().click();
  await label(p).getByText("Title", { exact: true }).first().waitFor();
  await drawn(p);
};
/** Opens these groups, each once. */
const unfold =
  (...titles) =>
  async (p) => {
    await choose(p);
    for (const title of titles) await label(p).locator("summary", { hasText: title }).click();
  };
/** The end of the panel. */
const down = (p) =>
  label(p).evaluate((e) => {
    e.scrollTop = e.scrollHeight;
  });
const at = (of, more) => ({
  name: of,
  at: `edit/cards/${of}`,
  until: (p) => p.locator("[data-card]"),
  act: choose,
  ...more,
});

export const states = [
  // The first has the screen that all of them are looked at in.
  at("strip", { files: { "screens/cards": screen } }),
  ...["value", "values", "mix", "forecast", "glance", "system", "buttons", "gone"].map((of) => at(of)),
  at("mix", { name: "more", act: unfold("More settings"), open: down }),
  at("forecast", { name: "arrangement", act: unfold("What is on it", "Arrangement"), open: down }),
  at("full", { act: unfold("Look of the card") }),
  at("full", {
    name: "limits",
    async act(p) {
      await unfold("Units, limits")(p);
      await label(p).getByRole("list", { name: "Values on the card" }).getByRole("button").first().click();
    },
    open: down,
  }),
  at("system", { name: "names", act: unfold("Units, limits"), open: down }),
  // Its highest is lower than its lowest, so the checker refuses it.
  at("full", {
    name: "wrong",
    async act(p) {
      await unfold("Units, limits")(p);
      await label(p).getByRole("list", { name: "Values on the card" }).getByRole("button").first().click();
      await label(p).getByLabel("Highest").fill("5");
      await p.keyboard.press("Enter");
      await label(p).getByRole("alert").waitFor();
    },
  }),
  at("strip", {
    name: "item",
    async act(p) {
      await choose(p);
      await label(p).getByRole("list", { name: "Start" }).getByRole("button", { expanded: false }).first().click();
    },
  }),
  at("value", { name: "list", open: (p) => label(p).locator('[aria-haspopup="listbox"]').first().click() }),
  at("empty", { until: text("Nothing is on this page yet."), act: undefined }),
  at("clock", {
    at: "edit/cards/gone",
    async act(p) {
      await p.locator('button[data-card="clock"]').click();
      await drawn(p);
    },
  }),
  at("value", { name: "page", act: (p) => button(p, "Fit").or(p.locator("body")).first().waitFor() }),
];
