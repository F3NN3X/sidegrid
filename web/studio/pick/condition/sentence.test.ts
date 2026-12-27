// Nothing of a condition is lost, its sentence says all that is in it, and "true now" is what the engine says.
import { expect, it } from "vitest";
import { type Get, holds, namesIn } from "../../../engine/logic/condition.ts";
import type { Condition, ConditionScalar } from "../../../formats/types.ts";
import { isItem } from "../../form/settings.ts";
import { allIn } from "../all.test-files.ts";
import { about, ask, asked, asksOf, grouped, groupOf, inWords, nowOf, type Sort, type Tell } from "./sentence.ts";

const OTHERS = [
  { value: "a", wave: 2 },
  { value: "a", is: { deep: 1 } },
  { all: ["a"], any: ["b"] },
  { all: [{ any: [{ all: ["a", { value: "b", above: 1 }] }, "c"] }, { some: 1 }] },
  { value: "a", above: "auto" },
];
const files = allIn((key, value) => (key === "if" || key === "when") && (typeof value === "string" || isItem(value)));
const all = [...files, ...OTHERS.map((one): [string, unknown] => [JSON.stringify(one), one])];

const tell: Tell = {
  name: (value) => value,
  sort: () => "number",
  over: () => 0,
  word: (_, word: ConditionScalar) => String(word),
};
const text = (value: unknown) => JSON.stringify(value);

it("finds the conditions there are", () => expect(files.length).toBeGreaterThan(300));

/** The same with the sentence at each place changed and changed back. */
function check(condition: unknown) {
  const own = asked(condition);
  if (own) {
    const { value, ask: what } = own;
    // About another value and back, and asked what it is asked.
    if (typeof condition === "string") expect(ask(value, what, "any")).toBe(condition);
    const other = about(condition as Condition, "other.value", "number", "number");
    expect(text(about(other, value, "number", "number"))).toBe(text(condition));
    if (what !== "is" && what !== "not")
      expect(text(ask(value, what, "any", condition as Condition))).toBe(text(condition));
  }
  const group = groupOf(condition);
  if (!group) return;
  const { way, parts } = group;
  expect(text(grouped(way, parts))).toBe(text(condition));
  for (const [at, part] of parts.entries()) {
    const changed = groupOf(grouped(way, parts.with(at, "other.value"))) as typeof group;
    expect(text(grouped(way, changed.parts.with(at, part)))).toBe(text(condition));
    check(part);
  }
}

it("keeps each of them, and tells all of it", () => {
  for (const [, condition] of all) {
    check(condition);
    const words = inWords(condition, tell);
    const isReadable = typeof condition === "string" || !OTHERS.includes(condition as never);
    if (isReadable) for (const name of namesIn(condition as Condition)) expect(words).toContain(name);
  }
});

it("shows nothing that it would lose a part of", () => {
  for (const one of OTHERS) expect(asked(one)).toBeUndefined();
  expect(groupOf(OTHERS[2])).toBeUndefined();
  expect(asked({ value: "a", is: 1, above: 2 })).toBeUndefined();
});

it("says it as people do", () => {
  const LABELS: Record<string, [string, Sort]> = {
    "cpu.load": ["Processor load", "number"],
    "cpu.max": ["Its limit", "number"],
    "game.running": ["A game", "switch"],
    "game.on": ["A game is running", "switch"],
    "ping.state": ["Whether the host answers", "text"],
    "media.title": ["Title", "text"],
    "obs.scenes": ["Scenes", "list"],
  };
  const own: Tell = {
    name: (value) => LABELS[value][0],
    sort: (value) => LABELS[value][1],
    over: () => 0,
    word: (value, word) => (value === "cpu.load" ? `${word} %` : String(word)),
  };
  const said = (condition: unknown) => inWords(condition, own);
  const cpu = { value: "cpu.load" };
  const title = { value: "media.title" };
  expect(said({ ...cpu, above: 80 })).toBe("Processor load is over 80 %");
  expect(said({ ...cpu, below: "cpu.max" })).toBe("Processor load is under Its limit");
  expect(said({ ...cpu, above: 20, below: 80 })).toBe("Processor load is between 20 % and 80 %");
  expect(said({ ...cpu, missing: true })).toBe("Processor load isn't known");
  expect(said({ ...cpu, changes: true })).toBe("Processor load changes");
  expect(said("game.running")).toBe("A game: yes");
  expect(said("!game.running")).toBe("A game: no");
  expect(said("game.on")).toBe("A game is running");
  expect(said("!game.on")).toBe("A game isn't running");
  expect(said({ value: "ping.state", is: ["no", "off"] })).toBe("The host answers: no or off");
  expect(said("obs.scenes")).toBe("Scenes has something in it");
  expect(said({ ...title, is: ["A", "B"] })).toBe("Title is A or B");
  expect(said({ ...title, not: ["A", "B"] })).toBe("Title isn't A nor B");
  expect(said({ ...title, has: "live" })).toBe("Title contains live");
  expect(said({ all: ["game.running", { any: ["!media.title", { ...cpu, above: 5 }] }] })).toBe(
    "A game: yes and (Title says nothing or Processor load is over 5 %)",
  );
});

it("is true now exactly when it holds, and otherwise says what isn't known", () => {
  const states: Record<string, unknown>[] = [
    {},
    { a: 5, b: 3 },
    { a: 5 },
    { a: 0 },
    { a: true },
    { a: false },
    { a: "x" },
    { a: "" },
    { a: [{ name: "x" }] },
    { a: null },
  ];
  const bodies = [
    ...asksOf("any").map((what) => ask("a", what, "any")),
    { value: "a", above: 1, below: 9 },
    { value: "a", above: "b" },
    { value: "a", is: ["x", 5] },
    { value: "a", not: "x" },
    { value: "a", has: "X" },
  ];
  const conditions = [
    ...bodies,
    ...bodies.flatMap((one) => [grouped("all", [one, "b"]), grouped("any", [one, "b"])]),
  ] as Condition[];
  for (const values of states) {
    const get: Get = (name) => values[name];
    for (const one of conditions)
      expect(nowOf(one, get) === "yes", `${text(one)} ${text(values)}`).toBe(holds(one, get));
  }
  const now = (condition: unknown, values: Record<string, unknown>) => nowOf(condition, (name) => values[name]);
  const over = { value: "a", above: 80 };
  expect([now(over, { a: 81 }), now(over, { a: 80 }), now(over, {})]).toEqual(["yes", "no", "unknown"]);
  expect(now({ value: "a", above: "b" }, { a: 5 })).toBe("unknown");
  expect(now({ value: "a", missing: true }, { a: 5 })).toBe("no");
  expect(now({ all: [over, "b"] }, { b: false })).toBe("no");
  expect(now({ all: [over, "b"] }, { b: true })).toBe("unknown");
  expect(now({ any: [over, "b"] }, { b: true })).toBe("yes");
  expect(now({ any: [over, "b"] }, { b: false })).toBe("unknown");
  expect(now(OTHERS[0], { a: 5 })).toBe("unknown");
});
