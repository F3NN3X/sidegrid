import { expect, test } from "vitest";
import { hold } from "./shape";

const wrong = (view: unknown): string | undefined => {
  try {
    hold(view, { $ref: "Element" }, ["view"], { leaves: [], elements: [] });
  } catch (error) {
    return (error as Error).message;
  }
};

test("a name from before 2.0 is said with the one it has now", () => {
  const cases: [unknown, string, string][] = [
    [{ meter: "a.level", hold: 2 }, "hold", "linger"],
    [{ meter: "a.level", scale: true }, "scale", "axis"],
    [{ spectrum: "a.level", hold: 2 }, "hold", "linger"],
    [{ web: "https://example.com", every: 5 }, "every", "minutes"],
    [{ share: "a.list", by: "item.b" }, "by", "of"],
    [{ clock: "now", seconds: true }, "seconds", "showSeconds"],
    [{ col: [{ text: "a" }], tap: { set: { picked: 1 } } }, "set", "remember"],
    [{ col: [{ text: "a" }], tap: [{ page: "b" }, { set: { picked: 1 } }] }, "set", "remember"],
  ];
  for (const [view, old, now] of cases)
    expect(wrong({ col: [view] })).toContain(`has "${old}", which is called "${now}" since Sidegrid 2.0`);
  expect(
    wrong({
      col: [
        { meter: "a.level", linger: 2 },
        { col: [{ text: "a" }], tap: { remember: { set: 1 } } },
      ],
    }),
  ).toBeUndefined();
});
