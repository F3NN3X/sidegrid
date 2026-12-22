import { useMemo } from "react";
import type { Widget, WireUnits } from "../../formats/types";
import { Scope, type Shared, type Told } from "../scope";
import type { Known } from "../values/known";
import { Names, type Placed } from "../values/names";

/** What reads values and is no card: the rail, the island. */
export interface Reads {
  units: WireUnits;
  known: Known;
  shared: Shared;
}

const NONE = {} as Widget;
const nothing = () => {};
/** Its size is never looked for, and what is on it says nothing of a card. */
const TOLD: Told = {
  failed: (error) => console.error("Something over the page can't be drawn:", error),
  reshaped: nothing,
  learnt: nothing,
  added: nothing,
  recount: nothing,
  means: nothing,
  loads: nothing,
};

/** Reads values as a card does, for what is no card. */
export function useOwnScope(id: string, { units, known, shared }: Reads): Scope {
  return useMemo(() => {
    const [card, my]: [Placed, Map<string, unknown>] = [{ id }, new Map()];
    return new Scope({ card, names: Names.of(card, NONE, known, my, shared.stats), my, units }, shared, TOLD);
  }, [id, units, known, shared]);
}
