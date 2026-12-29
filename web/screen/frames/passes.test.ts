import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { type Pass, Passes } from "./passes.ts";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const all = { frame: [0, 0, 9, 9] as [number, number, number, number], fingers: [{ id: 0, x: 1, y: 1 }] };
const on = { isSame: () => true };
const soon = () => vi.advanceTimersByTimeAsync(0);

/** Each answer comes when the test gives it. */
function made() {
  const sent: string[] = [];
  const answers: ((how: boolean) => void)[] = [];
  const told = { lost: vi.fn(), refused: vi.fn() };
  const send = ({ is, fingers }: Pass) => {
    sent.push(is === "move" ? `move ${fingers?.[0].x}` : is);
    return new Promise<boolean>((done) => answers.push(done));
  };
  const answer = async (how = true) => {
    answers.shift()?.(how);
    await soon();
  };
  return { passes: new Passes(send, told), sent, answer, told };
}

it("sends one at a time, and only moves become one", async () => {
  const { passes, sent, answer } = made();
  passes.push({ is: "down", ...all }, on);
  for (const x of [2, 3, 4]) passes.push({ is: "move", ...all, fingers: [{ id: 0, x, y: 1 }] }, on);
  passes.push({ is: "up", ...all }, on);
  passes.push({ is: "down", ...all }, on);
  expect(sent).toEqual(["down"]);
  for (let i = 0; i < 4; i++) await answer();
  expect(sent).toEqual(["down", "move 4", "up", "down"]);
});

it("goes on after an answer that never comes, and what was sent before says nothing of the next finger", async () => {
  const { passes, sent, answer, told } = made();
  passes.push({ is: "down", ...all }, on);
  await vi.advanceTimersByTimeAsync(800);
  expect(told.lost).toHaveBeenCalledTimes(1);
  expect(sent).toEqual(["down", "cancel"]);
  await answer();
  await answer();
  passes.push({ is: "down", ...all }, on);
  passes.cancel();
  passes.push({ is: "down", ...all }, on);
  await answer(false);
  expect(told.lost).toHaveBeenCalledTimes(1);
  await answer();
  expect(sent.slice(2)).toEqual(["down", "cancel", "down"]);
});
