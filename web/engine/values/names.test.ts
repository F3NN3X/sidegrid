import { expect, it } from "vitest";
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
  const names = new Names({ id: "a", widget: "mine/a" }, { settings } as unknown as Widget, known, new Map());
  const held: Record<string, unknown> = { "cpu.load": 5, "cpu.name": "Example 9", drives: [{ name: "C", temp: 40 }] };
  const asked = new Set<string>();
  const look = {
    live: (name: string) => asked.add(name) && held[name],
    own: () => {},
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
