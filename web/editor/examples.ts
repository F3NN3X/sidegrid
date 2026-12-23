// What Sidegrid's own sources have that is private, by what everybody can read in Sidegrid itself, and an example of each. Nothing of it is
// of the PC that runs Sidegrid.
import type { Source, Value } from "../formats/types.ts";
import { knownOf, valuesOf } from "../picture/samples.ts";
import { type Examples, setExamples } from "../studio/draw/examples.ts";

const files = import.meta.glob<Source>("../../builtin/sources/*/source.json", { eager: true, import: "default" });

const isPrivate = (value: Value) => (value as { private?: boolean }).private === true;

export function showExamples() {
  const hidden = Object.values(files).map((source) => ({
    ...source,
    values: Object.fromEntries(Object.entries(source.values ?? {}).filter(([, value]) => isPrivate(value))),
  }));
  setExamples({ known: knownOf(hidden), values: valuesOf(hidden, "usual", []) } satisfies Examples);
}
