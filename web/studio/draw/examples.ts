// Another PC that edits isn't told what is private. What a widget shows of that is an example there (web/editor/examples.ts).

import type { Live } from "../../engine/values/live.ts";
import type { WireValue } from "../../formats/types.ts";

export interface Examples {
  known: WireValue[];
  values: ReadonlyMap<string, unknown>;
}
let examples: Examples | undefined;
export const setExamples = (all: Examples) => {
  examples = all;
};

/** What each value is, with those that only an example is shown of. */
export const withExamplesKnown = (known: WireValue[]): WireValue[] => {
  if (!examples) return known;
  const there = new Set(known.map(({ id }) => id));
  return [...known, ...examples.known.filter(({ id }) => !there.has(id))];
};

/** In the place of a value of a plugin that nothing is known of here. */
const UNTOLD = "Not shown here";

/** The values of now, and the examples. */
export function withExamples(live: Live, isUntold: (name: string) => boolean): Live {
  const values = examples?.values;
  if (!values) return live;
  return {
    ...live,
    listen(name, listener) {
      if (!values.has(name)) return live.listen(name, listener);
      listener(name, values.get(name));
      return () => {};
    },
    get: (name) => (values.has(name) ? values.get(name) : isUntold(name) ? UNTOLD : live.get(name)),
    age: (name) => (values.has(name) || isUntold(name) ? 0 : live.age(name)),
  };
}
