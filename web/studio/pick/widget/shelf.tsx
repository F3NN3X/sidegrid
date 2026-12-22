import {
  type CSSProperties,
  type KeyboardEvent,
  memo,
  type PointerEvent,
  type ReactNode,
  useDeferredValue,
  useMemo,
  useRef,
} from "react";
import type { Screen } from "../../../formats/types.ts";
import { Text } from "../../../ui/field.tsx";
import type { Around } from "../../draw/around.ts";
import { oneCard, type wornOn } from "../../draw/one.ts";
import { USUAL } from "../../draw/room.ts";
import { Small } from "../../draw/small.tsx";
import { useAnswers } from "../value/now.ts";
import { type Shown, search } from "./kinds.ts";
import styles from "./shelf.module.css";
import { connectionFor } from "./thing.ts";

/** So many times as wide as high, and it has a line of its own. */
const WIDE = 3;
/** It is drawn in at most so many px, so that what is on it can still be read when it is this small. A widget works at any size over its least. */
const [ACROSS, ACROSS_WIDE] = [330, 640];
/** So many are there at once, which is more than are seen. The others come right after. */
const FIRST = 12;

/** The size a widget is drawn at here: its shape as it usually is. */
function sizeOf(around: Around, name: string): { width: number; height: number } {
  const { usual, min } = around.widgets.get(name)?.doc?.size ?? {};
  const { width, height } = usual ?? min ?? USUAL;
  const most = width / height > WIDE ? ACROSS_WIDE : ACROSS;
  const across = Math.max(min?.width ?? 0, Math.min(width, most));
  return { width: across, height: Math.max(min?.height ?? 0, Math.round((height * across) / width)) };
}

/** What a widget hasn't got, by the source it shows: undefined when it is there. */
export function useLacks(around: Around): (widget: Shown) => string | undefined {
  const answers = useAnswers();
  return ({ from }) => {
    if (from === undefined) return undefined;
    if (from.startsWith("pkg.")) {
      const own = around.connections.filter(({ of }) => of === from);
      if (own.length === 0) return "Nothing is connected";
      return own.some(({ id }) => answers(`${from}.${id}`) !== false) ? undefined : "Not there now";
    }
    const source = around.sources.find(({ id }) => id === from);
    return source && answers(source.reader) === false ? "Not there now" : undefined;
  };
}

interface TileProps {
  widget: Shown;
  /** The name of the screen it would be on: files beside it are found by that. */
  name: string;
  screen: Screen;
  lacks: string | undefined;
  /** Tab leads to it. */
  isFirst: boolean;
  onChoose: (widget: Shown) => void;
  onDrag: (widget: Shown, event: PointerEvent) => void;
  /** Undefined: here a press chooses none. */
  isOn: boolean | undefined;
}

/** Drawn again only when something of it is another: while somebody types they come and go. */
const Tile = memo(function Tile({ widget, name, screen, lacks, isFirst, onChoose, onDrag, isOn }: TileProps) {
  const { width, height } = screen.size;
  return (
    <li className={width / height > WIDE ? styles.wide : undefined}>
      <button
        type="button"
        data-widget={widget.name}
        data-tip={widget.about}
        aria-pressed={isOn}
        tabIndex={isFirst ? 0 : -1}
        onClick={() => onChoose(widget)}
        onPointerDown={(event) => onDrag(widget, event)}
      >
        <span style={{ "--shape": width / height } as CSSProperties}>
          <span>
            <Small name={name} screen={screen} />
          </span>
        </span>
        <b>{widget.title}</b>
        {lacks && <small>{lacks}</small>}
      </button>
    </li>
  );
});

/** The one that an arrow key leads to. */
function beside(all: HTMLElement[], from: HTMLElement, key: string): HTMLElement | undefined {
  const at = all.indexOf(from);
  if (key === "ArrowRight" || key === "ArrowLeft") return all[at + (key === "ArrowRight" ? 1 : -1)];
  const own = from.getBoundingClientRect();
  const isDown = key === "ArrowDown";
  const others = (isDown ? all.slice(at + 1) : all.slice(0, Math.max(at, 0)).reverse()).map((one) => ({
    one,
    box: one.getBoundingClientRect(),
  }));
  const next = others.find(({ box }) => (isDown ? box.top >= own.bottom : box.bottom <= own.top));
  if (!next) return undefined;
  const line = others.filter(({ box }) => Math.abs(box.bottom - next.box.bottom) < 4);
  const far = ({ left, right }: DOMRect) => Math.abs((left + right - own.left - own.right) / 2);
  return line.reduce((a, b) => (far(b.box) < far(a.box) ? b : a)).one;
}

interface Props {
  around: Around;
  /** What they wear. The same object as long as nothing of it is another. */
  worn: ReturnType<typeof wornOn>;
  /** The name of the screen they are drawn for, such as `mine/desk`: files beside it are found by that. */
  name: string;
  /** All there are. */
  widgets: readonly Shown[];
  /** Which of them are shown. Left out: all. */
  only?: (widget: Shown) => boolean;
  asked: string;
  onAsk: (asked: string) => void;
  onChoose: (widget: Shown) => void;
  /** Left out: none can be dragged from here. */
  onDrag?: (widget: Shown, event: PointerEvent) => void;
  /** The one that is chosen, where a press chooses one. */
  chosen?: string | null;
  /** It is what the place is for: they are larger, and scroll with all that is there. */
  isWhole?: boolean;
  /** What else stands beside the search. */
  tools?: ReactNode;
  /** What is said where none is left. */
  none?: ReactNode;
}

const ALL = () => true;

/** The widgets as they look on a page, with the user's values: by kind, or those that are looked for. */
export function Shelf(props: Props) {
  const {
    around,
    worn,
    name,
    widgets,
    only = ALL,
    asked,
    onAsk,
    onChoose,
    onDrag,
    chosen,
    isWhole,
    tools,
    none,
  } = props;
  const box = useRef<HTMLDivElement>(null);
  // Typing doesn't wait for the pictures.
  const later = useDeferredValue(asked);
  const listed = useMemo(() => widgets.filter(only), [widgets, only]);
  const all = useMemo(() => search(listed, later), [listed, later]);
  const hasRest = useDeferredValue(true, false);
  const found = hasRest ? all : all.slice(0, FIRST);
  const lacksOf = useLacks(around);
  // biome-ignore lint/correctness/useExhaustiveDependencies: of all that is there it is the widgets and the connections.
  const screens = useMemo(
    () =>
      new Map(
        widgets.map(({ name }) => {
          const connection = connectionFor(around, name);
          const { width, height } = sizeOf(around, name);
          const card = { id: "one", widget: name, at: [0, 0, 1, 1] as [number, number, number, number] };
          return [name, oneCard(worn, connection ? { ...card, connection } : card, width, height)];
        }),
      ),
    [widgets, worn, around.widgets, around.connections],
  );
  const now = useRef({ onChoose, onDrag });
  now.current = { onChoose, onDrag };
  // The same functions each time, so no tile is drawn again for them.
  const [choose, drag] = useMemo(
    () => [
      (one: Shown) => now.current.onChoose(one),
      (one: Shown, event: PointerEvent) => now.current.onDrag?.(one, event),
    ],
    [],
  );
  const onKeyDown = (event: KeyboardEvent) => {
    const from = event.target as HTMLElement;
    const all = [...(box.current?.querySelectorAll<HTMLElement>("[data-widget]") ?? [])];
    if (from.matches("input")) {
      const [first] = search(listed, asked);
      if (event.key === "Enter" && first) choose(first);
      else if (event.key === "ArrowDown") all[0]?.focus();
      else return;
    } else {
      if (!event.key.startsWith("Arrow")) return;
      const next = beside(all, from, event.key);
      // Up from the first ones is the search again.
      if (next) next.focus();
      else if (event.key === "ArrowUp") box.current?.querySelector("input")?.focus();
    }
    event.preventDefault();
  };
  const isLooking = later.trim() !== "";
  const kinds = isLooking ? [""] : [...new Set(found.map(({ kind }) => kind))];
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: what is in it has the focus, and the arrows go from one to the next.
    <div ref={box} className={isWhole ? `${styles.shelf} ${styles.whole}` : styles.shelf} onKeyDown={onKeyDown}>
      <div className={styles.tools}>
        <Text
          type="search"
          aria-label="Search the widgets"
          placeholder="Search the widgets"
          value={asked}
          onChange={({ target }) => {
            onAsk(target.value);
            box.current?.lastElementChild?.scrollTo(0, 0);
          }}
        />
        {tools}
      </div>
      {found.length === 0 && (none ?? <p className={styles.none}>No widget is about that.</p>)}
      <div className={styles.all}>
        {kinds.map((kind) => (
          <section key={kind} aria-label={kind || "Found"}>
            {kind && <h3>{kind}</h3>}
            <ul>
              {found
                .filter((one) => isLooking || one.kind === kind)
                .map((one) => (
                  <Tile
                    key={one.name}
                    widget={one}
                    name={name}
                    screen={screens.get(one.name) as Screen}
                    lacks={lacksOf(one)}
                    isFirst={one === found[0]}
                    onChoose={choose}
                    onDrag={drag}
                    isOn={chosen === undefined ? undefined : chosen === one.name}
                  />
                ))}
            </ul>
          </section>
        ))}
      </div>
    </div>
  );
}
