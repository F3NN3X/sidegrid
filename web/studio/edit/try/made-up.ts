// Made-up values in the place of those of now, to see how a screen does with them. They are only here in this window: nothing is sent, and
// what is asked of the server for a screen is asked as always. Loaded when somebody first wants them.
import type { Source } from "../../../engine/source.ts";
import type { WireValue } from "../../../formats/types.ts";
import type { Sample } from "../../../picture/samples.ts";
import { madeUp } from "../../draw/made-up.ts";
import type { Trying } from "./trying.ts";

const SAMPLES: Record<Exclude<Trying, "now" | "nothing">, Sample> = { long: "long", top: "largest" };

/** What gives the time goes on when nothing else is there. */
const CLOCK = "clock";

/** Nobody knows anything, but what time it is. */
function nothing(base: Source, known: readonly WireValue[]): Source {
  const { values } = base;
  const goesOn = new Set(known.filter(({ source }) => source === CLOCK).map(({ id }) => id));
  return {
    ...base,
    values: {
      listen: (name, listener) => (goesOn.has(name) ? values.listen(name, listener) : () => {}),
      get: (name) => (goesOn.has(name) ? values.get(name) : null),
      age: () => 0,
    },
    history: async () => undefined,
    wonder: () => {},
  };
}

export const tried = (base: Source, known: readonly WireValue[], trying: Exclude<Trying, "now">): Source =>
  trying === "nothing" ? nothing(base, known) : madeUp(base, known, SAMPLES[trying]);
