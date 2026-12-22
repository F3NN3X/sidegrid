import { afterEach, expect, it, vi } from "vitest";
import type { Live } from "../engine/values/live";
import { sourceOf } from "./source";

const MEGABYTE = 1024 * 1024;
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

/** A server whose answer never ends. `every` is how long it waits before it says more. Says how much of it was read, and what became of it. */
function endless(type: string, size: number, every?: Promise<void>) {
  const read = { asked: "", bytes: 0, isLeft: false };
  vi.stubGlobal("location", { hash: "#key" });
  vi.stubGlobal("fetch", async (path: string, { signal }: RequestInit) => {
    read.asked = path;
    const body = new ReadableStream({
      start: (to) =>
        signal?.addEventListener("abort", () => {
          read.isLeft = true;
          to.error(new Error("left"));
        }),
      async pull(to) {
        if (read.bytes > 0) await every;
        if (read.isLeft) return;
        read.bytes += size;
        to.enqueue(new Uint8Array(size));
      },
    });
    return new Response(body, { headers: { "content-type": type } });
  });
  return read;
}
const never = new Promise<void>(() => {});
const { file } = sourceOf({ onStatus: () => () => {} } as unknown as Live, () => {});

it("lets go of what is no picture, has no end, or isn't wanted any more", async () => {
  const clip = endless("video/mp4", MEGABYTE);
  expect(await file("files/clip.png")).toBeUndefined();
  expect(clip.isLeft && clip.bytes < 4 * MEGABYTE).toBe(true);

  const large = endless("image/png", MEGABYTE);
  expect(await file("files/large.png")).toBeUndefined();
  expect(large.isLeft && large.bytes < 30 * MEGABYTE).toBe(true);

  const other = endless("image/png", 1, never);
  const stop = new AbortController();
  const waits = file("files/other.png", stop.signal);
  await vi.waitFor(() => expect(other.bytes).toBeGreaterThan(0));
  stop.abort();
  expect(await waits).toBeUndefined();
  expect(other.isLeft).toBe(true);

  vi.useFakeTimers();
  const slow = endless("image/png", 1, never);
  const late = file("files/slow.png");
  await vi.advanceTimersByTimeAsync(60_000);
  expect(await late).toBeUndefined();
  expect(slow.isLeft).toBe(true);
});

it("asks for nothing but files by the name of one", async () => {
  const read = endless("text/html", 1);
  await file("files/../../commands");
  expect(read.asked).toBe("/api/screen/files/-/-/commands");
});
