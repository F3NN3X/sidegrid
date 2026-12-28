import { expect, it } from "vitest";
import type { Settings } from "../../formats/types.ts";
import { framesOf, type Read } from "./frames.ts";

it("says of an address on the user's own network what the settings of now say", () => {
  let now: ReturnType<Read["state"]> = { is: "reading" };
  const calls = new Set<() => void>();
  const put = (pages: string[]) => {
    now = { is: "saved", doc: { format: 1, network: { pages } } as Settings };
    for (const call of calls) call();
  };
  const settings: Read = {
    state: () => now,
    listen: (call) => {
      calls.add(call);
      return () => calls.delete(call);
    },
  };
  const { frame, onFrames } = framesOf(() => settings, new URL("http://studio.localhost:3922/studio/"));
  const nas = "http://nas.lan:8080/board";
  const said: unknown[] = [frame(nas), frame("youtube")];
  const stop = onFrames(() => said.push(frame(nas)));
  expect(said).toEqual([undefined, undefined]);
  put(["http://nas.lan:8080/"]);
  put([]);
  stop();
  put(["http://nas.lan:8080/"]);
  expect(said.slice(2)).toEqual([undefined, { why: expect.stringContaining("Settings › Network") }]);
  expect(frame("youtube")).toEqual({ why: expect.stringContaining("Enter a valid URL") });
  now = { is: "missing" };
  expect(frame(nas)).toEqual({ why: expect.any(String) });
});
