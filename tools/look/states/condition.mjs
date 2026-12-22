// The chooser of a condition by itself: no section has one yet.
import { button, LONG } from "../made-up.mjs";

const at = (name, condition, more) => ({
  name,
  page: "tests/e2e/condition.page.tsx",
  at: condition === undefined ? "" : encodeURIComponent(JSON.stringify(condition)),
  until: (p) => p.getByText("Only when"),
  // Until the values are there.
  act: (p) => p.waitForTimeout(700),
  ...more,
});
const load = { value: "cpu.load", above: 5 };

export const states = [
  at("none"),
  at("one", load),
  at("choose", load, { open: (p) => p.locator('[aria-haspopup="listbox"]').first().click() }),
  at("between", { value: "cpu.temp", above: 40, below: "gpu.temp" }),
  at("words", { value: "obs.state", is: ["live", "recording"] }),
  at("bytes", { value: "mem.used", above: 8_000_000_000 }),
  at("unknown", { value: "game.name", has: LONG }),
  at("group", { all: [load, "!obs.streaming", { any: [{ value: "media.title", is: "" }, "game.running"] }] }),
  at("deep", {
    any: [
      "game.running",
      { all: [load, { any: ["obs.streaming", { all: ["media.playing", { value: "x", wave: 1 }] }] }] },
    ],
  }),
  at("newer", { value: "cpu.load", above: 5, wave: { hard: true } }),
  at("asks", load, {
    async act(p) {
      await button(p, "And another one").click();
      await p.getByRole("combobox", { name: "Search the values" }).fill("processor");
      await p.keyboard.press("Enter");
      await p.getByRole("radio", { name: "One of these" }).click();
    },
  }),
];
