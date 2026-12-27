import { afterEach, describe, expect, it, vi } from "vitest";
import { lettersOf } from "./common";

afterEach(() => vi.unstubAllGlobals());

describe("lettersOf", () => {
  it("takes the first sign of the first two words", () => {
    expect(["Lantern harbour meadow", "élan", " ", "🇳🇴 flag"].map(lettersOf)).toEqual(["LH", "É", "", "🇳🇴F"]);
  });

  it("still has letters in a browser that knows no signs of several", () => {
    vi.stubGlobal("Intl", { ...Intl, Segmenter: undefined });
    expect(["Lantern harbour", "🎈 party", ""].map(lettersOf)).toEqual(["LH", "🎈P", ""]);
  });
});
