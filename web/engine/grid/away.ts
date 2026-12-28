// Which cards of a page wait for something, and aren't shown until it is so.
import { useEffect, useMemo, useReducer } from "react";
import type { Card, Page, Widget } from "../../formats/types";
import { holds } from "../logic/condition";
import { filled } from "../logic/filled";
import type { Shared } from "../scope";
import type { Known } from "../values/known";
import { Names } from "../values/names";
import type { Look } from "../values/readers";

/** Milliseconds that a card stays when it is no longer so: a value that goes back and forth round a limit moves nothing. */
const STAYS = 5000;
const NONE: ReadonlySet<string> = new Set();
const NO_WIDGET = {} as Widget;

/** The cards of one page that wait for something. */
class Waiting {
  away: ReadonlySet<string>;
  readonly #reads: [id: string, isSo: (look: Look) => boolean][];
  readonly #shared: Shared;

  constructor(cards: readonly Card[], known: Known, shared: Shared) {
    this.#shared = shared;
    const names = Names.of({ id: "page" }, NO_WIDGET, known, new Map(), shared);
    this.#reads = cards.flatMap(({ id, when }) => {
      if (when === undefined) return [];
      const isSo = (look: Look) => {
        const get = (name: string) => names.get(names.whole(name)(look), look);
        const fill = (text: string) => names.whole(text)(look);
        return holds(filled(when, fill, get), get);
      };
      return [[id, isSo] as const as [string, typeof isSo]];
    });
    this.away = new Set(this.#reads.filter(([, isSo]) => !shared.readers.once(isSo)).map(([id]) => id));
  }

  /** Looks at them from now on. `changed` is called when others are away. Returns how to stop. */
  start(changed: () => void): () => void {
    const timers = new Map<string, ReturnType<typeof setTimeout>>();
    const turn = (id: string, isAway: boolean) => {
      const next = new Set(this.away);
      if (isAway) next.add(id);
      else next.delete(id);
      this.away = next;
      changed();
    };
    const tell = (id: string, isSo: boolean) => {
      const isAway = this.away.has(id);
      if (isSo) {
        clearTimeout(timers.get(id));
        timers.delete(id);
        if (isAway) turn(id, false);
      } else if (!isAway && !timers.has(id)) {
        const goes = () => {
          timers.delete(id);
          turn(id, true);
        };
        timers.set(id, setTimeout(goes, STAYS));
      }
    };
    const failed = (error: unknown) => console.error("Can't tell whether a card is to be shown:", error);
    const ends = this.#reads.map(([id, isSo]) => this.#shared.readers.add((look) => tell(id, isSo(look)), failed));
    return () => {
      for (const end of ends) end();
      for (const timer of timers.values()) clearTimeout(timer);
    };
  }
}

/** The ids of the cards that aren't shown now. Without a page all are. */
export function useAway(page: Page | undefined, known: Known, shared: Shared | undefined): ReadonlySet<string> {
  const [, again] = useReducer((count: number) => count + 1, 0);
  const waiting = useMemo(() => {
    const cards = page?.cards.filter(({ when, off }) => when !== undefined && !off) ?? [];
    return shared && cards.length > 0 ? new Waiting(cards, known, shared) : undefined;
  }, [page, known, shared]);
  useEffect(() => waiting?.start(again), [waiting]);
  return waiting?.away ?? NONE;
}
