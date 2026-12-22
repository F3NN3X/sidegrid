import { expect, it } from "vitest";
import pc from "../../../builtin/sources/pc/source.json";
import cases from "../../../tests/cases/names.json";
import type { Widget } from "../../formats/types";
import { Known } from "./known";
import { Names } from "./names";
import type { Info } from "./reading";

it("asks the server only for what the screen may have, and never for what is no name", () => {
  const infos = new Map<string, Info>([
    ["cpu.name", { type: "text" }],
    ["drives", { type: "list", key: "name", fields: { temp: { unit: "°C" } } }],
  ]);
  const known = new Known(infos, ["cpu.load", "cpu.name", "drives", "sensors.*.*"]);
  const settings = [{ type: "value", id: "value", title: "Value", default: "" }];
  const names = Names.of({ id: "a", widget: "mine/a" }, { settings } as unknown as Widget, known, new Map());
  const held: Record<string, unknown> = { "cpu.load": 5, "cpu.name": "Example 9", drives: [{ name: "C", temp: 40 }] };
  const asked = new Set<string>();
  const look = {
    live: (name: string) => asked.add(name) && held[name],
    own: () => {},
    state: () => undefined,
    isOld: (name: string) => asked.add(name) && false,
    now: () => 0,
  };
  const read = (raw: string) => {
    const name = names.whole(raw)(look);
    names.isOld(name, look);
    return names.get(name, look);
  };
  expect(["cpu.load", "drives.c.temp"].map(read)).toEqual([5, 40]);
  for (const raw of ["{set.value}", "{cpu.name}", "cpu.load@max", "gpu.load", "sensors.a.{cpu.none}", "*"])
    expect(read(raw), raw).toBeUndefined();
  read("sensors.a.b");
  expect([...asked].sort()).toEqual(["cpu.load", "cpu.name", "drives", "sensors.a.b"]);
});

it("finds rows by a setting, against the cases both languages share", () => {
  const { settings, values, cases: all, uses } = cases;
  const infos = new Map(Object.entries(pc.values as Record<string, Info>));
  for (const { about, name, chosen, is, uses: more = [] } of all) {
    // The server gives no more than this.
    const known = new Known(infos, [...uses, ...more]);
    const card = { id: "a", widget: "mine/a", settings: chosen };
    const names = Names.of(card, { settings } as unknown as Widget, known, new Map());
    const look = {
      live: (one: string) => (values as Record<string, unknown>)[one],
      own: () => {},
      isOld: () => false,
      state: () => undefined,
      now: () => 0,
    };
    expect(names.get(names.whole(name)(look), look), about).toEqual(is);
  }
});
