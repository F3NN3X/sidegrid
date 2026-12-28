// What the values are now, for who chooses one. Only what is asked for is listened to, and that is only what is seen.
import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Known } from "../../../engine/values/known.ts";
import { Names } from "../../../engine/values/names.ts";
import { type Look, Readers } from "../../../engine/values/readers.ts";
import type { Info } from "../../../engine/values/reading.ts";
import type { Widget, WireUnits, WireValue } from "../../../formats/types.ts";
import { clock } from "../../../screen/source.ts";
import { useAround } from "../../draw/around.ts";
import { theLive } from "../../live.ts";
import { allOf, type Found, hasNames, isOffered, type Only } from "./found.ts";
import { written } from "./written.ts";

const NONE: readonly never[] = [];

/** Whether who reads something answers now. Undefined: nobody has said yet how any of them is doing. */
export function useAnswers(): (reader: string | undefined) => boolean | undefined {
  const live = theLive();
  const read = () =>
    Object.entries(live.sources())
      .flatMap(([id, { state }]) => (state === "stopped" ? [] : [id]))
      .join(" ");
  const there = useSyncExternalStore(live.onStates, read);
  return useMemo(() => {
    const all = new Set(there.split(" "));
    return (reader) => (there === "" ? undefined : reader !== undefined && all.has(reader));
  }, [there]);
}

/** What is in these lists. Each is listened to until it is there: who is in it stays the same while somebody chooses. */
function useRows(lists: readonly WireValue[]): ReadonlyMap<string, readonly unknown[]> {
  const [rows, setRows] = useState<ReadonlyMap<string, readonly unknown[]>>(new Map());
  useEffect(() => {
    const ends = lists.map(({ id }) => {
      let isOver = false;
      const stop = theLive().listen(id, (_, value) => {
        if (isOver || !Array.isArray(value)) return;
        isOver = true;
        // It can be there at once, before anybody knows how to stop.
        queueMicrotask(() => stop());
        setRows((before) => new Map(before).set(id, value));
      });
      return () => {
        isOver = true;
        stop();
      };
    });
    return () => {
      for (const end of ends) end();
    };
  }, [lists]);
  return rows;
}

/** What can be chosen in here instead of every value there is, such as only the settings of a widget. */
export const Offered = createContext<readonly Found[] | undefined>(undefined);

/** Every value there is to choose. The same list as long as nothing of it is another. */
export function useValues(only?: Only): readonly Found[] {
  const offered = useContext(Offered);
  const { known = NONE, sources = NONE } = useAround() ?? {};
  const rows = useRows(useMemo(() => known.filter(hasNames), [known]));
  const answers = useAnswers();
  return useMemo(
    () => offered?.filter(({ type }) => isOffered(type, only)) ?? allOf({ known, sources, rows, answers, only }),
    [offered, known, sources, rows, answers, only],
  );
}

/** Reads values by their names as a card does. */
export interface Reads {
  names: Names;
  readers: Readers;
  units: WireUnits | undefined;
}

const made = new WeakMap<readonly WireValue[], Names>();
/** The names of all there are, as a card has its own. */
function namesOf(known: readonly WireValue[]): Names {
  const had = made.get(known);
  if (had) return had;
  const infos = new Map(known.map((one) => [one.id, one as Info]));
  const names = Names.of({ id: "" } as never, {} as Widget, new Known(infos, [...infos.keys()]), new Map());
  made.set(known, names);
  return names;
}

export function useReads(): Reads {
  const { known = NONE, units } = useAround() ?? {};
  const readers = useMemo(() => new Readers(theLive(), clock), []);
  useEffect(() => () => readers.close(), [readers]);
  const names = useMemo(() => namesOf(known), [known]);
  return useMemo(() => ({ names, readers, units }), [names, readers, units]);
}

/** Undefined: nobody has said yet. Empty: there is nothing now. */
function told(id: string, { names, units }: Reads, look: Look): string | undefined {
  const value = names.get(id, look);
  if (value === undefined && !names.isSaid(id, look)) return undefined;
  return units ? written(value, names.info(id), units, look.now) : "";
}

/** Milliseconds in which the server says what a value is. Of one that isn't there it says nothing. */
const SOON = 800;

/** What a value is now with its unit, as long as somebody shows it. Undefined: that isn't known yet. Empty: there is nothing now. */
export function useNow(id: string, reads: Reads): string | undefined {
  const { readers } = reads;
  const [now, setNow] = useState(() => readers.once((look) => told(id, reads, look)));
  useEffect(
    () =>
      readers.add(
        (look) => setNow(told(id, reads, look)),
        (error) => console.error(`Can't read the current value of ${id}.`, error),
      ),
    [readers, id, reads],
  );
  const [isLate, setLate] = useState(false);
  useEffect(() => {
    const timer = setTimeout(setLate, SOON, true);
    return () => clearTimeout(timer);
  }, []);
  return now ?? (isLate ? "" : undefined);
}

/** What names are called that mean something only where they stand, such as `set.spin` in a widget. Undefined: it is none of those. */
export const CalledHere = createContext<(name: string) => string | undefined>(() => undefined);

/** What people call a value, as a card does. A name nobody knows stands for itself. */
export function useNameOf(): (value: string) => string {
  const { known = NONE } = useAround() ?? {};
  const names = useMemo(() => namesOf(known), [known]);
  const here = useContext(CalledHere);
  const [, again] = useReducer((count: number) => count + 1, 0);
  /** The lists that were looked in and aren't there yet. */
  const lacks = useRef(new Set<string>());
  lacks.current = new Set();
  useEffect(() => {
    const ends = [...lacks.current].map((list) =>
      theLive().listen(list, (_, value) => value !== undefined && value !== null && again()),
    );
    return () => {
      for (const end of ends) end();
    };
  });
  const live = (list: string) => {
    const rows = theLive().get(list);
    if (rows === undefined || rows === null) lacks.current.add(list);
    return rows;
  };
  return (value) => here(value) ?? names.called(value, { live }).label ?? value;
}
