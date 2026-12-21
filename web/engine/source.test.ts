import { expect, it } from "vitest";

const files = import.meta.glob(["./**/*.{ts,tsx}", "../screen/**/*.{ts,tsx}", "!**/*.test.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

/** Ways to have text read as a page or as styles. What a package has in it would then be a part of the page. */
const NEVER = /innerHTML|outerHTML|insertAdjacentHTML|createContextualFragment|document\.write|cssText|["'`]style["'`]/;

it("puts nothing into a display's page as text that is read as HTML or as styles", () => {
  expect(Object.keys(files).length).toBeGreaterThan(20);
  expect(Object.keys(files).filter((name) => NEVER.test(files[name]))).toEqual([]);
});
