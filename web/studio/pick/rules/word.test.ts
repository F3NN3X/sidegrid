// What a rule says after a touch: that the rules wait, whatever the rule itself still waits for.
import { expect, it } from "vitest";
import type { Rule, Screen, WireRules, WireRulesDisplay } from "../../../formats/types.ts";
import { wordOf } from "./word.ts";

const rule: Rule = { id: "hot", when: { value: "gpu.load", above: 10 }, page: "games" };
const screen = { pages: [{ id: "games" }], rules: [rule] } as unknown as Screen;

const said = (more: Partial<WireRulesDisplay>) => {
  const display = { id: "a", title: "Desk", connections: 1, page: "main", holding: [], ...more };
  const stands = { rules: [{ rule, holds: true, lacks: [] }], displays: [display] } as unknown as WireRules;
  return wordOf(rule, { stands, screen, is: "saved", nameOf: String, timeOf: () => "13:06" })?.words[0];
};

it("says that somebody touched the display before the seconds a rule has to hold", () => {
  const [soon, past] = [Date.now() + 60_000, Date.now() - 1000];
  const touched = "True now, but somebody touched the display. Rules go on at 13:06";
  for (const at of [soon, past]) expect(said({ waits: soon, holding: [{ id: "hot", at }] })).toBe(touched);
  expect(said({ waits: past, holding: [{ id: "hot", at: soon }] })).toBe("True now, but not for 3 seconds yet");
});
