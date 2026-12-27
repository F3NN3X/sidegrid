// The panel on the right in Edit: the settings of a card, or of the page.
import { readFileSync } from "node:fs";
import { button, LONG, programs, text } from "../made-up.mjs";
import { hills, lay } from "./library.mjs";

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
    page("refused", [
      card("picture", [0, 0, 5, 7], { id: "refused", settings: { picture: "https://pictures.example/gone.png" } }),
      card("picture", [5, 0, 1, 1], { id: "small", settings: { picture: "https://pictures.example/gone.png" } }),
    ]),
    page("opens", [{ id: "opens", widget: "mine/looked-drives", at: [0, 0, 4, 6], opens: { hot: false } }]),
    page("programs", [
      card("clock", [0, 0, 3, 4], {
        id: "programs",
        tap: ["editor-0123456789ab", "somebodys-tool-ba9876543210"].map((program) => ({
          do: "programs.start",
          with: { program },
        })),
      }),
    ]),
    page("touch", [
      card("clock", [0, 0, 3, 4], {
        id: "touch",
        swipe: { left: { do: "obs.stream" }, if: "clock.day" },
        tap: [{ page: "mix" }, { do: "obs.stream" }],
        hold: {
          keys: [
            { title: "Louder", icon: "volume", tap: { do: "audio.level", with: { channel: "main", value: 80 } } },
            { title: LONG, tap: [{ screen: "mine/cards" }, { do: "media.play" }] },
            { icon: "home", tap: { keys: [{ tap: { page: "mix" } }] } },
          ],
        },
      }),
    ]),
  ],
};

/** Opens more about a drive by itself. */
const drives = {
  format: 1,
  title: "Drives",
  icon: "disk",
  size: { min: { width: 200, height: 120 }, usual: { width: 420, height: 240 } },
  my: { open: "" },
  view: { repeat: "drives", as: { text: "{item.name}" } },
  details: {
    open: "my.open",
    from: "drives",
    title: "{item.name}",
    view: { text: "{item.temp}" },
    opens: [
      { id: "hot", title: "When a drive gets too hot", when: { value: "item.temp", above: 60 } },
      { id: "full", title: "When a drive is almost full", when: { value: "item.load", above: 95 }, seconds: 60 },
    ],
  },
};

/** What the user has in the library: icons, and pictures that can be one. */
const library = Object.fromEntries([
  ...["home", "music", "game"].map((name) => [
    `mine/files/my-${name}.svg`,
    readFileSync(new URL(`../../../builtin/icons/${name}.svg`, import.meta.url)),
  ]),
  ...["evening", "mountains", "logo"].map((name, n) => [`mine/files/${name}.png`, hills(200, 150, n)]),
]);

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
const steps = (p, name) => p.getByRole("list", { name });
const iconOf = (p) => label(p).locator('[aria-haspopup="listbox"][aria-labelledby]').first();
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
  at("strip", { files: { "widgets/looked-drives": drives, "screens/cards": screen }, before: lay(library) }),
  ...["value", "values", "mix", "forecast", "glance", "system", "buttons", "gone"].map((of) => at(of)),
  at("mix", { name: "more", act: unfold("More settings"), open: down }),
  at("system", { name: "levels", act: unfold("More settings"), open: down }),
  at("forecast", { name: "arrangement", act: unfold("What is on it", "Arrangement"), open: down }),
  at("full", { act: unfold("Look of the card") }),
  at("opens"),
  at("refused", {
    answers: { "/api/outside-picture": { refuses: { status: 502, code: "picture", say: "It is no picture." } } },
  }),
  at("system", {
    name: "shape",
    async act(p) {
      await unfold("Shape and drawing")(p);
      await label(p).getByLabel("Corners", { exact: true }).selectOption("own");
      await label(p).getByLabel("Glow round the card", { exact: true }).selectOption("soft");
    },
    open: down,
  }),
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
  at("touch", { act: unfold("Tap, hold and swipe") }),
  at("touch", {
    name: "touch-page",
    async act(p) {
      await unfold("Tap, hold and swipe")(p);
      await steps(p, "When tapped")
        .getByRole("button", { name: /Opens Mix/ })
        .first()
        .click();
    },
  }),
  at("touch", {
    name: "touch-command",
    async act(p) {
      await unfold("Tap, hold and swipe")(p);
      await steps(p, "When tapped")
        .getByRole("button", { name: /Start or stop/ })
        .first()
        .click();
    },
    open: down,
  }),
  at("touch", {
    name: "touch-commands",
    async act(p) {
      await unfold("Tap, hold and swipe")(p);
      await steps(p, "When tapped")
        .getByRole("button", { name: /Start or stop/ })
        .first()
        .click();
    },
    open: (p) => label(p).getByLabel("What", { exact: false }).first().click(),
  }),
  ...[
    ["program", /Starts Editor/],
    ["program-stranger", /isn't allowed/],
  ].map(([name, step]) =>
    at("programs", {
      name,
      answers: programs,
      async act(p) {
        await unfold("Tap, hold and swipe")(p);
        await steps(p, "When tapped").getByRole("button", { name: step }).first().click();
      },
      open: down,
    }),
  ),
  at("programs", {
    name: "program-chooser",
    answers: programs,
    async act(p) {
      await unfold("Tap, hold and swipe")(p);
      await button(label(p), "And then").first().click();
      await p.getByRole("menuitem", { name: "Start a program" }).click();
      await p.getByRole("list", { name: "Known on this PC" }).waitFor();
    },
  }),
  at("touch", {
    name: "touch-kinds",
    act: unfold("Tap, hold and swipe"),
    open: (p) => button(label(p), "And then").first().click(),
  }),
  at("touch", {
    name: "touch-keys",
    async act(p) {
      await unfold("Tap, hold and swipe")(p);
      await steps(p, "When held")
        .getByRole("button", { name: /Opens 3 more/ })
        .first()
        .click();
      await steps(p, "Keys")
        .getByRole("button", { name: /^Louder/ })
        .first()
        .click();
      await steps(p, "When touched").getByRole("button").first().click();
    },
    open: down,
  }),
  at("touch", {
    name: "touch-deep",
    async act(p) {
      await unfold("Tap, hold and swipe")(p);
      await steps(p, "When held")
        .getByRole("button", { name: /Opens 3 more/ })
        .first()
        .click();
      await steps(p, "Keys")
        .getByRole("button", { name: /^Opens 1 more key/ })
        .first()
        .click();
      await steps(p, "When touched")
        .getByRole("button", { name: /^Opens 1 more key/ })
        .first()
        .click();
    },
    open: down,
  }),
  at("touch", {
    name: "touch-swipe",
    async act(p) {
      await unfold("Tap, hold and swipe")(p);
      await steps(p, "When swiped to the left").scrollIntoViewIfNeeded();
    },
  }),
  at("clock", { name: "touch-none", at: "edit/cards/system", act: unfold("Tap, hold and swipe") }),
  at("touch", { name: "icons", open: (p) => iconOf(p).click() }),
  at("touch", {
    name: "icons-search",
    async open(p) {
      await iconOf(p).click();
      await p.getByLabel("Search the icons").fill("sound");
    },
  }),
  at("touch", {
    name: "icons-own",
    async open(p) {
      await iconOf(p).click();
      await p.getByRole("radio", { name: "Yours" }).click();
      await p.waitForFunction(() => document.querySelectorAll("[role=option] img").length > 5);
    },
  }),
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
