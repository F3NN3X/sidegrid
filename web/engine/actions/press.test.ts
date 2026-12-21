import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { WireDo } from "../../formats/types";
import { pressKey } from "./press";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test("a finger that is gone before its down was heard still ends with one up", async () => {
  const said: (string | undefined)[] = [];
  let heard = (_: boolean) => {};
  const send = (command: WireDo) => {
    said.push(command.finger);
    if (command.finger !== "down") return Promise.resolve(true);
    return new Promise<boolean>((done) => {
      heard = done;
    });
  };
  const up = pressKey(send, "one", "sidegrid-1", "4");
  up();
  up();
  await vi.advanceTimersByTimeAsync(5000);
  expect(said).toEqual(["down"]);
  heard(false);
  await vi.advanceTimersByTimeAsync(5000);
  expect(said).toEqual(["down", "up"]);
});

test("it says that it is still there until it is up", async () => {
  const said: (string | undefined)[] = [];
  const send = async (command: WireDo) => {
    said.push(command.finger);
    return true;
  };
  const up = pressKey(send, "one", "sidegrid-1", "4");
  await vi.advanceTimersByTimeAsync(4100);
  up();
  await vi.advanceTimersByTimeAsync(9000);
  expect(said).toEqual(["down", "still", "still", "up"]);
  // Nobody would notice that this page is gone.
  pressKey(send, undefined, "sidegrid-1", "4")();
  await vi.advanceTimersByTimeAsync(9000);
  expect(said.slice(4)).toEqual([undefined]);
});
