import { expect, test } from "vitest";
import { Log } from "./log";

const SPAN = 300_000;
/** A log that was told these words, each a second after the one before, from a moment on. */
function told(words: (string | undefined)[], from = 0, log = new Log()) {
  words.forEach((word, i) => {
    log.say(word, from + i * 1000, SPAN);
  });
  return log;
}

test("a stretch has every word that was said in it", () => {
  const log = told(["ok", "ok", "warning", undefined, "danger"]);
  expect(log.between(0, 1500)).toEqual(["ok"]);
  expect(log.between(0, 4500)).toEqual(["ok", "warning", "danger"]);
  expect(log.between(3200, 3900)).toEqual([]);
});

test("what nobody looked at is empty, and says nothing of itself", () => {
  const log = told(["ok", "ok"], 60_000, told(["ok", "ok"]));
  expect(log.between(0, 1000)).toEqual(["ok"]);
  expect(log.between(2000, 59_000)).toEqual([]);
  expect(log.between(60_000, 61_000)).toEqual(["ok"]);
});

test("a clock that is put back takes along what came after, and goes on from there", () => {
  const log = told(["warning", "warning"], 4000, told(["ok", "ok", "ok", "ok", "ok", "ok", "danger", "danger"]));
  expect(log.between(0, 3500)).toEqual(["ok"]);
  expect(log.between(4500, 9000)).toEqual(["warning"]);
});

test("what is older than the strip is let go, and what holds from before stays", () => {
  const log = told(["ok"], SPAN + 3000, told(["danger", "warning", "ok", "ok"]));
  log.say("ok", SPAN + 4000, SPAN);
  expect(log.between(0, 1500)).toEqual([]);
});
