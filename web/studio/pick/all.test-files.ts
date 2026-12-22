// Every file there is with actions or conditions in it, for the tests of the choosers: Sidegrid's own, those of the packages that the
// tests know, and the screens they draw.
const FILES = import.meta.glob<unknown>(
  [
    "../../../builtin/**/*.json",
    "../../../crates/*/tests/fixtures/**/*.json",
    "../../../tests/cases/conditions.json",
    "../../../tests/e2e/*.json",
  ],
  { eager: true, import: "default" },
);

type Fields = Record<string, unknown>;

/** All the fields that are one of what is looked for, each once. */
export function allIn(isOne: (key: string, value: unknown, of: Fields) => boolean): [string, unknown][] {
  const found = new Map<string, unknown>();
  const look = (node: unknown) => {
    if (!node || typeof node !== "object") return;
    for (const [key, value] of Object.entries(node)) {
      if (!Array.isArray(node) && isOne(key, value, node as Fields)) found.set(JSON.stringify(value), value);
      look(value);
    }
  };
  for (const file of Object.values(FILES)) look(file);
  return [...found];
}
