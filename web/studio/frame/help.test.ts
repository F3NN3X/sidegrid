import { articles, widgets } from "virtual:help";
import { expect, test } from "vitest";

const store = new Map<string, string>();
// What the studio's address is read from, which a test has none of.
Object.assign(globalThis, {
  location: { hash: "", search: "" },
  navigation: {},
  window: { addEventListener: () => {} },
  localStorage: { getItem: (name: string) => store.get(name) ?? null, setItem: () => {} },
});
const { OF_SECTION, OF_SETTINGS } = await import("../help/where.ts");
const { SECTIONS } = await import("./sections.ts");
const { GROUPS } = await import("../settings/rows.ts");

const all = new Set(
  articles.flatMap(({ id, blocks }) => [id, ...blocks.flatMap((b) => (b.is === "heading" ? [`${id}/${b.id}`] : []))]),
);
const missing = (places: readonly (string | undefined)[]) => places.filter((to) => !to || !all.has(to));

// Good test, it found this: a new section had no article.
test("F1 has an article for every section, every group of Settings and every built-in widget", () => {
  expect(missing(SECTIONS.map(({ id }) => OF_SECTION[id]))).toEqual([]);
  expect(missing(Object.values(OF_SECTION))).toEqual([]);
  expect(missing(GROUPS.map(({ id }) => OF_SETTINGS[id]))).toEqual([]);
  expect(missing([...Object.values(widgets), "widgets/widgets-from-elsewhere"])).toEqual([]);
});

test("what a part of the page says F1 opens is there", () => {
  const files = import.meta.glob<string>("../**/*.tsx", { query: "?raw", import: "default", eager: true });
  const said = Object.values(files).flatMap((text) =>
    [...text.matchAll(/\b(?:data-)?help="([^"]*)"/g)].map(([, to]) => to),
  );
  expect(said.length).toBeGreaterThan(3);
  expect(missing(said)).toEqual([]);
});
