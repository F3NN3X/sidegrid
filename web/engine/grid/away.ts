// Which cards of a page wait for something, and aren't shown until it is so. Those of the other pages are looked at too: when their page
// comes, it is known already how it lies.
import { useEffect, useMemo, useReducer, useRef } from "react";
import type { Card, Page, Widget } from "../../formats/types";
import { holds, namesIn } from "../logic/condition";
import { filled } from "../logic/filled";
import type { Shared } from "../scope";
import type { Known } from "../values/known";
import { isMicrophone } from "../values/microphone";
import { Names } from "../values/names";
import type { Look } from "../values/readers";

/** Milliseconds that a card stays when it is no longer so: a value that goes back and forth round a limit moves nothing. */
const STAYS = 5000;
/** Milliseconds that a value which was asked for is waited for. One that hasn't come by then isn't known. */
const COMES = 2000;
/** What a reader waits for that has to know which page is shown. */
const PAGE = "page shown";
const NONE: ReadonlySet<string> = new Set();
const NO_WIDGET = {} as Widget;

interface Said {
  isSo: boolean;
  /** A value it asks for hasn't come yet, so it can be otherwise in a moment. */
  isComing: boolean;
}

interface One {
  card: Card;
  page: string;
  read: (look: Look) => Said;
}

/** The cards of all pages that wait for something. */
class Waiting {
  /** Those of the page that aren't shown. All of its cards, as long as nobody can say how they lie. */
  away: ReadonlySet<string> = NONE;
  #page: string;
  readonly #pages: readonly Page[];
  readonly #shared: Shared;
  readonly #all = new Map<string, One>();
  readonly #said = new Map<string, Said>();
  readonly #hidden = new Set<string>();
  /** Those that nothing could be said of so far. */
  readonly #open = new Set<string>();
  /** Those whose value was waited for long enough. */
  readonly #late = new Set<string>();
  readonly #going = new Map<string, ReturnType<typeof setTimeout>>();
  readonly #coming = new Map<string, ReturnType<typeof setTimeout>>();

  /** `before`: the same from before something of the screen or the values was another. What it showed doesn't go at once. */
  constructor(pages: readonly Page[], page: string, known: Known, shared: Shared, before: Waiting | undefined) {
    this.#pages = pages;
    this.#page = page;
    this.#shared = shared;
    const names = Names.of({ id: "page" }, NO_WIDGET, known, new Map(), shared);
    for (const { id: on, cards } of pages)
      for (const card of cards) {
        const { id, when, off } = card;
        if (when === undefined || off) continue;
        const hears = namesIn(when).some(isMicrophone);
        const read = (look: Look): Said => {
          if (hears) look.own(PAGE);
          // A microphone is only open for what is seen.
          if (hears && on !== this.#page) return { isSo: false, isComing: true };
          let isComing = false;
          const get = (name: string) => {
            const whole = names.whole(name)(look);
            isComing ||= names.isComing(whole, look);
            return names.get(whole, look);
          };
          const isSo = holds(
            filled(when, (text) => names.whole(text)(look), get),
            get,
          );
          return { isSo, isComing };
        };
        this.#all.set(id, { card, page: on, read });
        const said = shared.readers.once(read);
        this.#said.set(id, said);
        const was = before?.hid(id);
        if (said.isComing && was === undefined) this.#open.add(id);
        const stays = was === false && on === page;
        const isHidden = said.isComing ? (was ?? true) : !said.isSo && !stays;
        if (isHidden) this.#hidden.add(id);
      }
    this.#tellPage();
  }

  /** Whether this one is hidden. Undefined: nothing could be said of it so far. */
  hid(id: string): boolean | undefined {
    return this.#all.has(id) && !this.#open.has(id) ? this.#hidden.has(id) : undefined;
  }

  /** Another page is shown. It lies at once as it is to lie. */
  show(page: string) {
    if (page === this.#page) return;
    this.#page = page;
    for (const [id, one] of this.#all) {
      const said = this.#said.get(id);
      if (one.page !== page || !said || said.isComing) continue;
      this.#stop(this.#going, id);
      if (said.isSo) this.#hidden.delete(id);
      else this.#hidden.add(id);
    }
    this.#tellPage();
  }

  /** Looks at them from now on. `changed` is called when others of the page are away. Returns how to stop. */
  start(changed: () => void): () => void {
    const turn = (id: string, isHidden: boolean) => {
      if (isHidden) this.#hidden.add(id);
      else this.#hidden.delete(id);
      this.#open.delete(id);
      if (this.#all.get(id)?.page !== this.#page) return;
      this.#tellPage();
      changed();
    };
    const settle = (id: string, isSo: boolean) => {
      const isHidden = this.#hidden.has(id);
      if (isSo || isHidden) {
        this.#stop(this.#going, id);
        if (isSo === isHidden || this.#open.has(id)) turn(id, !isSo);
      } else if (this.#all.get(id)?.page !== this.#page) turn(id, true);
      else if (!this.#going.has(id)) {
        const goes = () => {
          this.#going.delete(id);
          turn(id, true);
        };
        this.#going.set(id, setTimeout(goes, STAYS));
      }
    };
    const tell = (id: string, said: Said) => {
      this.#said.set(id, said);
      if (!said.isComing) this.#late.delete(id);
      if (!said.isComing || this.#late.has(id)) {
        this.#stop(this.#coming, id);
        settle(id, said.isSo);
      } else if (!this.#coming.has(id)) {
        const isLate = () => {
          this.#coming.delete(id);
          this.#late.add(id);
          settle(id, this.#said.get(id)?.isSo === true);
        };
        this.#coming.set(id, setTimeout(isLate, COMES));
      }
    };
    const failed = (error: unknown) => console.error("Can't tell whether a card is to be shown:", error);
    const { readers } = this.#shared;
    const ends = [...this.#all].map(([id, { read }]) => readers.add((look) => tell(id, read(look)), failed));
    return () => {
      for (const end of ends) end();
      for (const timers of [this.#going, this.#coming]) for (const id of [...timers.keys()]) this.#stop(timers, id);
    };
  }

  /** Has those looked at again that depend on which page it is. */
  again() {
    this.#shared.readers.changed(PAGE);
  }

  #stop(timers: Map<string, ReturnType<typeof setTimeout>>, id: string) {
    clearTimeout(timers.get(id));
    timers.delete(id);
  }

  #tellPage() {
    const own = [...this.#all].filter(([, { page }]) => page === this.#page);
    // The cards beside it would lie in its place for a moment, and jump back.
    const isOpen = own.some(([id, { card }]) => card.closes && this.#open.has(id));
    const cards = isOpen ? (this.#pages.find(({ id }) => id === this.#page)?.cards ?? []) : [];
    this.away = new Set(isOpen ? cards.map(({ id }) => id) : own.flatMap(([id]) => (this.#hidden.has(id) ? [id] : [])));
  }
}

/** The ids of the cards of this page that aren't shown now. Without a page all are. */
export function useAway(
  pages: readonly Page[],
  page: string | undefined,
  known: Known,
  shared: Shared | undefined,
): ReadonlySet<string> {
  const [, again] = useReducer((count: number) => count + 1, 0);
  const last = useRef<Waiting>(undefined);
  const first = useRef(page);
  first.current = page;
  const isOn = page !== undefined && pages.some(({ cards }) => cards.some(({ when }) => when !== undefined));
  const waiting = useMemo(() => {
    const on = first.current;
    last.current = shared && isOn && on !== undefined ? new Waiting(pages, on, known, shared, last.current) : undefined;
    return last.current;
  }, [pages, isOn, known, shared]);
  if (page !== undefined) waiting?.show(page);
  useEffect(() => waiting?.start(again), [waiting]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is told of each other page.
  useEffect(() => waiting?.again(), [waiting, page]);
  return waiting?.away ?? NONE;
}
