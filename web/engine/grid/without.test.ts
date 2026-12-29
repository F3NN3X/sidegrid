// That a card which isn't shown leaves its place to those beside it, and that no two cards ever lie on each other then.
import { expect, it } from "vitest";
import type { Card } from "../../formats/types";
import { without } from "./without";

const card = (id: string, at: Card["at"], closes = true): Card => ({ id, widget: "a/b", at, closes });
const places = (cards: Card[], ...away: string[]) =>
  Object.fromEntries(without(cards, new Set(away)).map(({ id, at }) => [id, at]));

it("gives the place to the card beside it, and to several that are together as long", () => {
  const row = [card("a", [0, 0, 2, 2]), card("b", [2, 0, 2, 2]), card("c", [4, 0, 2, 2])];
  expect(places(row, "b")).toEqual({ a: [0, 0, 4, 2], c: [4, 0, 2, 2] });
  expect(places(row, "a")).toEqual({ b: [0, 0, 4, 2], c: [4, 0, 2, 2] });
  expect(places(row, "a", "b")).toEqual({ c: [0, 0, 6, 2] });
  const above = [card("a", [0, 0, 3, 2]), card("b", [3, 0, 1, 2]), card("wide", [0, 2, 4, 1])];
  expect(places(above, "wide")).toEqual({ a: [0, 0, 3, 3], b: [3, 0, 1, 3] });
});

it("leaves it empty when the card keeps its place, or when nobody beside it fits", () => {
  const row = [card("a", [0, 0, 2, 2]), card("b", [2, 0, 2, 2], false)];
  expect(places(row, "b")).toEqual({ a: [0, 0, 2, 2] });
  const higher = [card("a", [0, 0, 2, 3]), card("b", [2, 0, 2, 2])];
  expect(places(higher, "b")).toEqual({ a: [0, 0, 2, 3] });
});
