// What the server would refuse is never sent: with it, nothing else on the screen would be saved.
import { expect, it } from "vitest";
import { isWhole, wrongIn } from "./braces.ts";

const wrong = (text: string) => wrongIn(text, (name) => ["cpu.load", "mem.used", "mem.total"].includes(name));

it("takes a text only with braces that fit, about values there are", () => {
  for (const text of ["", "Hi", "Hi {cpu.load}", "{cpu.load:pct}{mem.used of mem.total}", "{this.games.{set.league}}"])
    expect(wrong(text), text).toBeUndefined();
  for (const text of [
    "{",
    "Hi {",
    "Hi {cpu.load",
    "}",
    "{}",
    "{cpu.load:}",
    "{a b}",
    "{{cpu.load}",
    "{name}",
    "{cpu.load of x}",
  ])
    expect(wrong(text), text).toBeDefined();
});

it("keeps only what was whole", () => {
  for (const text of ["{set.pc}", "Hi {name}"]) expect(isWhole(text), text).toBe(true);
  for (const text of ["", "Hi", "{", "Hi {name", "}", 3, undefined]) expect(isWhole(text), String(text)).toBe(false);
});
