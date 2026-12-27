import { expect, test } from "vitest";
import { contrast } from "./colors";
import { readableShare, through } from "./ground";

const of = (dark: string, light: string) => ({ dark, light, all: light, isClear: false });
const [WHITE, BLACK] = [of("#e8e8ea", "#ffffff"), of("#000000", "#101010")];

test("no more of a picture is seen than lets the text be read, whatever is on it", () => {
  for (const [text, card] of [
    ["#ffffff", "#1a1b20"],
    ["#1a1b20", "#ffffff"],
  ])
    for (const tones of [WHITE, BLACK, undefined]) {
      const share = readableShare([text], [card], tones, 1);
      expect(share).toBeGreaterThan(0.2);
      for (const on of through([card], tones, share)) expect(contrast(text, on)).toBeGreaterThanOrEqual(4.5);
    }
  // What does no harm is seen as much as is asked for.
  expect(readableShare(["#ffffff"], ["#1a1b20"], BLACK, 0.7)).toBe(0.7);
  // A theme with less than that itself doesn't lose all of the picture.
  expect(readableShare(["#777777"], ["#1a1b20"], BLACK, 0.7)).toBe(0.7);
});
