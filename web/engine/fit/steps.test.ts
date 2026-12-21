import { expect, it } from "vitest";
import { inStep, type Steps } from "./steps";

it("goes on with the other cards when one throws or doesn't end, and lets one that is slow go on by itself", () => {
  const said: string[] = [];
  let time = 0;
  function* good(name: string): Steps {
    said.push(`${name} writes`);
    yield;
    said.push(`${name} reads`);
    yield;
    said.push(`${name} ends`);
  }
  // biome-ignore lint/correctness/useYield: it throws before it could.
  function* bad(): Steps {
    throw new Error("bad");
  }
  function* endless(): Steps {
    for (;;) yield;
  }
  function* slow(): Steps {
    for (;;) {
      time += 100;
      yield;
    }
  }
  const failed: string[] = [];
  const late: Steps[] = [];
  const add = (steps: Steps) => ({
    steps,
    failed: (error: unknown) => failed.push((error as Error).message),
    late: () => late.push(steps),
  });
  inStep(
    [bad(), good("a"), endless(), slow(), good("b")].map(add),
    () => said.push("laid out"),
    () => time,
  );
  expect(said.slice(0, 6)).toEqual(["a writes", "b writes", "laid out", "a reads", "b reads", "a ends"]);
  expect(failed).toEqual(["bad", "it doesn't come to an end"]);
  // It goes on where it was, and longer than beside the others, but not for ever.
  expect(late).toHaveLength(1);
  const { steps, failed: say } = add(late[0]);
  inStep(
    [{ steps, failed: say }],
    () => {},
    () => time,
  );
  expect(failed.at(-1)).toBe("it takes longer than 3000 ms");
});
