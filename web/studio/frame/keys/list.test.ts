import { expect, test } from "vitest";
import { isKey, SHORTCUTS } from "./list.ts";

const key = (key: string, more = {}) => ({
  key,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  metaKey: false,
  ...more,
});

test("a shortcut is its own keys and no others", () => {
  expect(isKey(key("z", { ctrlKey: true }), "undo")).toBe(true);
  expect(isKey(key("Z", { ctrlKey: true, shiftKey: true }), "undo")).toBe(false);
  expect(isKey(key("Z", { ctrlKey: true, shiftKey: true }), "redo")).toBe(true);
  expect(isKey(key("?", { shiftKey: true }), "shortcuts")).toBe(true);
  expect(isKey(key("ArrowLeft", { shiftKey: true }), "move")).toBe(false);
  expect(isKey(key("+", { ctrlKey: true, shiftKey: true }), "zoomIn")).toBe(true);
  expect(Object.keys(SHORTCUTS).length).toBeGreaterThan(0);
});

// Settings is a window of its own, with keys of its own and no `?`.
const APART = /^(\.\/|\.\.\/keys\/|\.\.\/\.\.\/settings\/)|\.test\./;
/** A key held with another is read through the list. So is every letter, sign and key that deletes. */
const OWN = [
  /\b(ctrlKey|altKey|metaKey)\b/,
  /\bkey(\.toLowerCase\(\))?\s*[!=]==\s*"([^" ]|Delete|Backspace|Insert|F\d+)"/,
];

test("no file of the studio has a shortcut that isn't in the list", () => {
  const files = import.meta.glob<string>("../../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true });
  const found = Object.entries(files)
    .filter(([path, text]) => !APART.test(path) && OWN.some((own) => own.test(text)))
    .map(([path]) => path);
  expect(Object.keys(files).length).toBeGreaterThan(100);
  expect(found).toEqual([]);
});
