import { expect, test } from "vitest";
import type { Screen, ScreenBackground } from "../../../formats/types.ts";
import { ofPicture, onBack, turned, withPicture } from "./changes.ts";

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

test("a page without anything of its own has no background in the file, and one that is gone changes nothing", () => {
  const plain = onBack("page", "one", () => ({}))(screen) as Screen;
  expect("background" in plain.pages[0]).toBe(false);
  expect(onBack("page", "gone", (now) => ({ ...now, dim: 1 }))(screen)).toBeUndefined();
});

test("another picture or kind keeps what still holds", () => {
  const { middle: _, speed: __, ...rest } = back;
  expect(withPicture(back, "mine/hill.webp")).toEqual({ ...rest, picture: "mine/hill.webp" });
  expect(withPicture(back, "mine/sea.webm")).toBe(back);
  expect(ofPicture({ picture: "mine/sea.webp", dim: 40, middle: [20, 80] }, "{media.cover}")).toEqual({
    picture: "{media.cover}",
    dim: 40,
  });
  const colored = turned("page", "one", "color", ["screen", "accent"])(screen);
  expect(colored?.pages[0].background).toEqual({ color: "screen", tint: back.tint });
});

test("as all pages, a page keeps nothing that would hide what those have", () => {
  const colors: [string, string] = ["screen", "accent"];
  const asAll = turned("page", "one", "theme", colors)(screen) as Screen;
  expect("background" in asAll.pages[0]).toBe(false);
  expect(asAll.background).toEqual(screen.background);
  // Where they have nothing, a tint over the theme's own hides nothing.
  const alone = { ...screen, background: undefined } as Screen;
  expect(turned("page", "one", "theme", colors)(alone)?.pages[0].background).toEqual({ tint: back.tint });
});
