import { expect, it } from "vitest";
import examples from "../../crates/sidegrid-formats/tests/pieces.json";
import type { Widget } from "../formats/types.ts";
import { filledIn, type Pieces } from "./piece.ts";

type Example = { name: string; pieces: Pieces; widget: Widget; filled: Widget };
const all = examples as unknown as Example[];

it.each(all)("fills in as the server does: $name", ({ widget, pieces, filled }) => {
  expect(filledIn(widget, pieces)).toEqual(filled);
});

it("leaves a widget without one as it is, and never puts one object in two places", () => {
  const plain = { format: 1, title: "W", icon: "cpu", view: { col: [{ text: "a" }] } } as Widget;
  expect(filledIn(plain, {})).toBe(plain);
  const pieces = { a: { format: 1, title: "A", view: { text: "x" } } } as Pieces;
  const twice = { format: 1, title: "W", icon: "cpu", view: { row: [{ piece: "a" }, { piece: "a" }] } } as Widget;
  const { row } = filledIn(twice, pieces).view as unknown as { row: object[] };
  expect(row[0]).toEqual(row[1]);
  expect(row[0]).not.toBe(row[1]);
});
