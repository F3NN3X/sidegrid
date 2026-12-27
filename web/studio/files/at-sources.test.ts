import { expect, test } from "vitest";
import type { Settings } from "../../formats/types.ts";
import { withHidden, withNear, withPart, withSourceName } from "./at-sources.ts";

const before: Settings = { format: 1, units: { wind: "kn" } };

test("a source keeps its other settings when one is changed, and leaves nothing empty behind", () => {
  const named = withHidden(withSourceName(before, "pc", "My tower"), "steam", true);
  expect(named.sources).toEqual({ names: { pc: "My tower" }, hidden: ["steam"] });
  expect(withHidden(named, "steam", true)).toEqual(named);
  expect(withSourceName(withHidden(named, "steam", false), "pc", undefined)).toEqual(before);
});

test("which part Auto means is saved beside the others, and goes again", () => {
  const both = withPart(withPart(before, "gpu", "Card 2"), "adapter", "Ethernet");
  expect(both.pc).toEqual({ gpu: "Card 2", adapter: "Ethernet" });
  expect(withPart(withPart(both, "gpu", undefined), "adapter", undefined)).toEqual(before);
});

test("how soon is near is saved, 0 too, and the usual isn't", () => {
  expect(withNear(before, 0).calendar).toEqual({ near: 0 });
  expect(withNear(withNear(before, 30), 15)).toEqual(before);
});
