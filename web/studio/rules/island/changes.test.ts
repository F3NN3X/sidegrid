// Nothing of an island is lost in its editor: every one of the fixtures and all that is ready, with each control left at what it says, is the
// same file. And what is changed is as it was with one undo.
import { expect, it } from "vitest";
import type { Condition, Island, IslandRule, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { back, diff, put as putParts } from "../../files/parts.ts";
import {
  addReady,
  addRule,
  addValue,
  MOMENT,
  type OnIsland,
  onIsland,
  onRule,
  onValues,
  removeRule,
  setIdle,
  setOn,
  setOne,
  setSeconds,
  setWhen,
  setWord,
  stepRule,
  wordsOf,
} from "./changes.ts";
import { LOOKS, lookOf, setLook } from "./looks.ts";
import { RANKS, READY } from "./ready.ts";

const FILES = import.meta.glob<string>(
  [
    "../../../../crates/sidegrid-formats/tests/fixtures/packages/*/screens/*/screen.json",
    "../../../../builtin/screens/*/screen.json",
  ],
  { eager: true, import: "default", query: "?raw" },
);
const files = Object.entries(FILES).flatMap(([name, text]): [string, Screen][] => {
  const doc = JSON.parse(text) as Screen;
  return doc.island ? [[name.split("/").slice(-4, -1).join("/"), doc]] : [];
});
const bare = { format: 1, title: "Bare", pages: [] } as unknown as Screen;
const ready = READY.reduce((doc, { rule }) => onIsland(addReady(rule))(doc) as Screen, bare);
const all: [string, Screen][] = [...files, ["all that is ready", ready]];
const written = (doc: unknown) => JSON.stringify(doc);
const WORDS = ["time", "date", "next"] as const;

it("has islands with all there is", () => {
  const has = (one: (island: Island) => unknown) =>
    expect(all.some(([, { island }]) => island && one(island))).toBe(true);
  for (const key of ["idle", "values", "edge", "shape", "size", "colors", "rules", "close"] as const)
    has((island) => island[key] !== undefined);
  expect(ready.island?.rules?.map(({ id }) => id)).toEqual(RANKS);
});

it.each(all)("%s is the same file after its editor", (_, doc) => {
  const island = doc.island as Island;
  const words = wordsOf(island);
  const look = LOOKS.find(({ id }) => id === lookOf(island))?.look;
  const same: OnIsland[] = [
    ...(Object.keys(island) as (keyof Island)[]).map((key) => setOne(key, island[key])),
    setOn(!island.off),
    setIdle(words ? "list" : (island.idle as "line")),
    ...(words ? WORDS.map((word) => setWord(word, words.includes(word))) : []),
    ...(island.values ? [onValues((list) => [...list])] : []),
    ...(look ? [setLook(look)] : []),
    ...(island.rules ?? []).flatMap(({ id, when, seconds }) => [
      onRule(id, setWhen(when)),
      onRule(id, setSeconds(seconds)),
      ...(["title", "show", "icon", "open", "tap", "hold", "for", "off"] as const).map((key) =>
        onRule(id, (now) => put(now, key, now[key])),
      ),
    ]),
  ];
  for (const change of same) expect(written(onIsland(change)(doc))).toBe(written(doc));

  const first = island.rules?.[0]?.id;
  const others: Change<Screen>[] = [
    ...LOOKS.map(({ look }) => setLook(look)),
    setOn(island.off === true),
    setIdle(words ? "line" : "list"),
    addValue("ping.time"),
    setOne("edge", "left"),
    addRule({ title: "Another", when: "game.running", show: "{game.name}" } as IslandRule),
    ...(first ? [removeRule(first), stepRule(first, 1), onRule(first, (now) => put(now, "off", !now.off))] : []),
  ].map(onIsland);
  for (const change of others) {
    const next = change(doc) as Screen;
    if (next === undefined) continue;
    expect(written(putParts(back(diff(doc, next)), next, true).doc)).toBe(written(doc));
  }
});

it("has nothing the server would refuse", () => {
  const after = (...changes: OnIsland[]) => changes.reduce<Island>((now, change) => change(now) ?? now, {});
  // Values and their word come and go together, and something is always there.
  expect(after(addValue("a"))).toEqual({ idle: ["time", "values"], values: [{ value: "a" }] });
  expect(
    after(
      addValue("a"),
      onValues(() => []),
    ),
  ).toEqual({});
  expect(
    after(
      addValue("a"),
      setWord("time", false),
      onValues(() => []),
    ),
  ).toEqual({});
  expect(after(addValue("a"), setIdle("line"))).toEqual({ idle: "line" });
  expect(after(addValue("a"), addValue("b"), addValue("c"), addValue("d")).values).toHaveLength(3);
  // What has just changed says for how long.
  const moment = { value: "game.running", changes: true } as Condition;
  const own = after(addRule({ title: "Music", when: "game.running", show: "" } as IslandRule));
  const id = own.rules?.[0]?.id as string;
  expect((onRule(id, setWhen(moment))(own) as Island).rules?.[0]?.seconds).toBe(MOMENT);
  expect(after(() => own, onRule(id, setWhen(moment)), onRule(id, setSeconds(undefined))).rules?.[0]?.seconds).toBe(
    MOMENT,
  );
});
