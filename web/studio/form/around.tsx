// What a form knows beside its settings: the values there are, which rows a list has now, and the pages of the screen.
import { createContext, type ReactNode, useContext, useEffect, useMemo, useReducer, useRef } from "react";
import type { Drawn } from "../../engine/source.ts";
import { Known } from "../../engine/values/known.ts";
import { Names, type Placed } from "../../engine/values/names.ts";
import { type Look, Readers } from "../../engine/values/readers.ts";
import type { Info } from "../../engine/values/reading.ts";
import { shownOn } from "../../engine/values/several.ts";
import type { Page, Scenes, Screen, Widget, WirePartCommand, WireValue } from "../../formats/types.ts";
import { clock } from "../../screen/source.ts";
import { type Around, useAround } from "../draw/around.ts";
import { isEditor } from "../editor.ts";
import { same } from "../files/parts.ts";
import { useFile } from "../files/use.ts";
import { theLive } from "../live.ts";

export interface FormAround {
  /** What a name says, a setting's too: as the engine reads it. */
  names: Names;
  known: readonly WireValue[];
  /** Those that a key can open. */
  pages: readonly Pick<Page, "id" | "title">[];
  /** All that can be shown instead of this screen, by its name. */
  screens: Around["screens"];
  /** What can be done. */
  can: readonly WirePartCommand[];
  /** What the programs are called that a key may start, by their ids. */
  programs: ReadonlyMap<string, string>;
  /** The same of the scenes. Undefined: nobody knows them yet, or another PC isn't told. */
  scenes: ReadonlyMap<string, string> | undefined;
  /** What is chosen here is for a scene. */
  isScene: boolean;
  /** How large the display is, in px. */
  size: Screen["size"];
  /** What the widget remembers, as it starts out. */
  memory: NonNullable<Widget["my"]>;
  /** It is a card on a page, which can fill the display. */
  isCard: boolean;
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
  isCard?: boolean;
  isScene?: boolean;
  children: ReactNode;
}

const NO_PAGES: FormAround["pages"] = [];
const NO_WIDGET = {} as Widget;
const NO_SCENES: Scenes = { format: 1, scenes: [] };
const USUAL: Screen["size"] = { width: 1920, height: 1080 };
const NOTHING: Pick<FormAround, "screens" | "can" | "memory"> = { screens: new Map(), can: [], memory: {} };

export function FormProvider(props: Props) {
  const { card, widget = NO_WIDGET, drawn, pages = NO_PAGES, isCard = false, isScene = false, children } = props;
  const { known, own } = drawn;
  const { values, connections = [] } = own;
  const size = own.screen?.size ?? USUAL;
  const { screens, can } = useAround() ?? NOTHING;
  const { my: memory = NOTHING.memory } = widget;
  const { doc: settings } = useFile("settings");
  const approved = settings?.safety?.approved;
  const programs = useMemo(() => new Map(approved?.map(({ id, title }) => [id, title])), [approved]);
  const { doc: ofScenes } = useFile("scenes", undefined, NO_SCENES);
  const all = isEditor ? undefined : ofScenes?.scenes;
  const scenes = useMemo(() => all && new Map(all.map(({ id, title }) => [id, title])), [all]);
  const readers = useMemo(() => new Readers(theLive(), clock), []);
  useEffect(() => () => readers.close(), [readers]);
  const infos = useMemo(() => new Known(new Map(known.map((one) => [one.id, one as Info])), values), [known, values]);
  const names = useMemo(() => {
    const several = shownOn(card, connections, widget.source);
    return Names.of(card, widget, infos, new Map(Object.entries(widget.my ?? {})), { several });
  }, [card, widget, infos, connections]);
  const around = useMemo(
    () => ({ names, known, pages, screens, can, programs, scenes, isScene, size, memory, isCard, readers }),
    [names, known, pages, screens, can, programs, scenes, isScene, size, memory, isCard, readers],
  );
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
