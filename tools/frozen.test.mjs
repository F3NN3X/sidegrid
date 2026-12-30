import { expect, test } from "vitest";
import { broken } from "./frozen.mjs";

const defs = () => ({
  Widget: {
    type: "object",
    properties: {
      title: { type: "string", maxLength: 40, pattern: "\\S" },
      size: { enum: ["S", "M"] },
      view: { $ref: "#/$defs/Element" },
    },
    required: ["title"],
    additionalProperties: false,
  },
  Element: { oneOf: [{ $ref: "#/$defs/Text" }, { $ref: "#/$defs/Row" }, { type: "string" }] },
  Text: { type: "object", properties: { text: { type: "string" } }, required: ["text"], additionalProperties: false },
  Row: {
    type: "object",
    properties: { row: { type: "array", items: { $ref: "#/$defs/Element" }, maxItems: 9 } },
    required: ["row"],
    additionalProperties: false,
  },
});
const after = (change) => {
  const now = defs();
  change(now);
  return now;
};

test("a format may gain things", () => {
  const more = after(({ Widget, Element, Text, Row }) => {
    Widget.properties.new = { type: "number" };
    Widget.properties.size.enum.push("L");
    Widget.properties.title.maxLength = 60;
    Widget.properties.title.pattern = "^$|\\S";
    Element.oneOf.unshift({ type: "number" });
    Text.properties.size = { type: "string" };
    delete Row.properties.row.maxItems;
  });
  expect(broken(defs(), more, ["Widget"])).toEqual([]);
});

test.each([
  ["a field that goes", ({ Widget }) => delete Widget.properties.size],
  ["a field that is needed now", ({ Widget }) => Widget.required.push("size")],
  [
    "a new field that is needed",
    ({ Text }) => {
      Text.properties.new = { type: "string" };
      Text.required.push("new");
    },
  ],
  ["a word that goes", ({ Widget }) => Widget.properties.size.enum.pop()],
  ["words that no longer fit", ({ Widget }) => (Widget.properties.size = { type: "string", minLength: 2 })],
  ["another type", ({ Text }) => (Text.properties.text.type = "number")],
  ["less room", ({ Row }) => (Row.properties.row.maxItems = 8)],
  ["a limit where there was none", ({ Text }) => (Text.properties.text.minLength = 1)],
  ["a pattern where there was none", ({ Text }) => (Text.properties.text.pattern = "^a")],
  ["another pattern", ({ Widget }) => (Widget.properties.title.pattern = "^$|^a")],
  ["a form that goes", ({ Element }) => Element.oneOf.pop()],
  ["a definition that goes", (all) => delete all.Row],
])("a format may not lose anything: %s", (_, change) => {
  expect(broken(defs(), after(change), ["Widget"])).not.toEqual([]);
});

test("what is said to others stays there, and may gain things", () => {
  const less = after(({ Widget }) => Widget.required.pop());
  expect(broken(defs(), less, ["Widget"], true)).not.toEqual([]);
  expect(broken(defs(), less, ["Widget"])).toEqual([]);
  const more = after(({ Widget }) => Widget.required.push("size"));
  expect(broken(defs(), more, ["Widget"], true)).toEqual([]);
  const wider = after(({ Text }) => (Text.properties.text = { anyOf: [{ type: "string" }, { type: "null" }] }));
  expect(broken(defs(), wider, ["Widget"], true)).not.toEqual([]);
  expect(broken(defs(), wider, ["Widget"])).toEqual([]);
});
