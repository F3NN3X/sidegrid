import { expect, it } from "vitest";
import { partOf } from "./part.ts";

it.each([
  ["", "pages", ""],
  ["pages/desk/main", "pages", "desk/main"],
  ["alerts/hot", "alerts", "hot"],
  ["island/desk", "island", "desk"],
  ["scenes/night", "scenes", "night"],
  ["desk", "pages", "desk"],
  ["desk/main", "pages", "desk/main"],
  ["pages/alerts/main", "pages", "alerts/main"],
  ["pages/pages", "pages", "pages"],
])("#rules/%s is %s of %s", (address, part, rest) => {
  const parts = (text: string) => text.split("/").filter(Boolean);
  expect(partOf(parts(address))).toEqual({ part, rest: parts(rest) });
});
