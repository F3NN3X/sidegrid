import { expect, test } from "vitest";
import type { Screen, ScreenBackground } from "../../../formats/types.ts";
import { onBack } from "./changes.ts";

const back: ScreenBackground = {
  color: "screen",
  gradient: { from: "#112233", to: "card", angle: 200 },
  picture: "mine/sea.webm",
  fit: "contain",
  middle: [20, 80],
  motion: "drift",
  speed: 0.5,
  dim: 30,
  blur: 4,
  tint: { color: "accent", by: 20 },
};
const screen = {
  title: "Desk",
  background: { color: "#000000" },
  pages: [
    { id: "one", title: "One", cards: [], background: back },
    { id: "two", title: "Two", cards: [] },
  ],
} as unknown as Screen;

test("with one thing in it changed, the rest of a background is written back as it was", () => {
  const changed = onBack("page", "one", (now) => ({ ...now, dim: 60 }))(screen);
  expect(changed).toEqual({
    ...screen,
    pages: [{ ...screen.pages[0], background: { ...back, dim: 60 } }, screen.pages[1]],
  });
  expect(onBack("page", "one", (now) => ({ ...now, dim: 30 }))(changed as Screen)).toEqual(screen);
  expect(onBack("screen", "one", (now) => ({ ...now, blur: 2 }))(screen)).toEqual({
    ...screen,
    background: { color: "#000000", blur: 2 },
  });
});
