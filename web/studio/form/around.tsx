// What a form knows beside its settings: the values there are, which rows a list has now, and the pages of the screen.
import { createContext, type ReactNode, useContext, useEffect, useMemo, useReducer, useRef } from "react";
import type { Drawn } from "../../engine/source.ts";
import { Known } from "../../engine/values/known.ts";
import { Names, type Placed } from "../../engine/values/names.ts";
import { type Look, Readers } from "../../engine/values/readers.ts";
import type { Info } from "../../engine/values/reading.ts";
import { shownOn } from "../../engine/values/several.ts";
import type { Page, Widget, WireCommand, WireValue } from "../../formats/types.ts";
import { clock } from "../../screen/source.ts";
import { same } from "../files/parts.ts";
import { theLive } from "../live.ts";

export interface FormAround {
  /** What a name says, a setting's too: as the engine reads it. */
  names: Names;
  known: readonly WireValue[];
  /** Those that a key can open. */
  pages: readonly Pick<Page, "id" | "title">[];
  commands: Readonly<Record<string, WireCommand>>;
}

const Shared = createContext<(FormAround & { readers: Readers }) | undefined>(undefined);

export function useFormAround() {
  const around = useContext(Shared);
  if (!around) throw new Error("A form stands in a FormProvider.");
  return around;
}

interface Props {
  /** Whose settings they are. What isn't on a card is given as one that has them. */
  card: Placed;
  /** What declares them. */
  widget: Widget | undefined;
  drawn: Drawn;
  pages?: FormAround["pages"];
  children: ReactNode;
}

const NO_PAGES: FormAround["pages"] = [];
const NO_WIDGET = {} as Widget;

export function FormProvider({ card, widget = NO_WIDGET, drawn, pages = NO_PAGES, children }: Props) {
  const { known, own } = drawn;
  const { values, connections = [], commands = {} } = own;
  const readers = useMemo(() => new Readers(theLive(), clock), []);
  useEffect(() => () => readers.close(), [readers]);
  const infos = useMemo(() => new Known(new Map(known.map((one) => [one.id, one as Info])), values), [known, values]);
  const names = useMemo(() => {
    const several = shownOn(card, connections, widget.source);
    return Names.of(card, widget, infos, new Map(Object.entries(widget.my ?? {})), { several });
  }, [card, widget, infos, connections]);
  const around = useMemo(() => ({ names, known, pages, commands, readers }), [names, known, pages, commands, readers]);
  return <Shared value={around}>{children}</Shared>;
}

/**
 * What `read` finds among the values of now, and again whenever that is something else. A value that only goes up and down draws nothing
 * again as long as the same is made of it. `read` is the same function as long as it reads the same.
 */
export function useRead<T>(read: (look: Look) => T): T {
  const { readers } = useFormAround();
  const [, again] = useReducer((count: number) => count + 1, 0);
  const held = useRef<{ read: typeof read; found: T }>(undefined);
  if (held.current?.read !== read) {
    const found = readers.once(read);
    held.current = { read, found: held.current && same(held.current.found, found) ? held.current.found : found };
  }
  useEffect(
    () =>
      readers.add(
        (look) => {
          const found = read(look);
          if (same(found, held.current?.found)) return;
          held.current = { read, found };
          again();
        },
        (error) => console.error("What a form reads can't be read:", error),
      ),
    [readers, read],
  );
  return held.current.found;
}

/** What people call a value. A name nobody knows stands for itself. */
export function useNameOf(): (value: string) => string {
  const { names } = useFormAround();
  return (value) => names.about(value)?.label ?? value;
}
