import {
  type CSSProperties,
  type PointerEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { arrange } from "../../engine/arrange.ts";
import type { Size } from "../../engine/grid/place.ts";
import type { Drawn } from "../../engine/source.ts";
import type { Card, Widget } from "../../formats/types.ts";
import { Segments } from "../../ui/segments.tsx";
import { Drawing } from "../draw/drawing.tsx";
import { type AsDisplay, useDrawn } from "../draw/drawn.ts";
import { oneCard } from "../draw/one.ts";
import { grown, largeOf, STEPS, sizesOf } from "../draw/sizes.ts";
import { useFormAround } from "../form/around.tsx";
import { FROM_SCRIPT, KINDS, nameOf, type Part, partAt } from "../pick/part/parts.ts";
import type { Seen } from "../pick/part/tree.tsx";
import styles from "./canvas.module.css";
import { calledOf } from "./layouts.ts";
import type { Seat } from "./seat.ts";

/** What the engine tells of each card when it has found its size: see engine/fit/card.ts. */
const FITTED = "sidegrid-fitted";
const PLAIN: AsDisplay = { effects: "none" };
/** After so long without a change it is looked for what the smallest is now, in ms. */
const REST = 400;
/** Between the sizes, and what is under each of them, in px. */
const [GAP, UNDER] = [28, 46];
/** What is written under a size needs so much, however narrow the size is. */
const WORDS = 126;
/** With less than this there is room for one at a time, unless all of them stand below each other in no less than this of their size. */
const [NARROW, SMALLEST] = [620, 0.4];

export type Which = "small" | "page" | "large";
export interface Arranged {
  /** Which arrangement each size has now, also one that isn't on show. */
  by: Partial<Record<Which, string>>;
  /** Those that are on show, in any size. */
  shown: readonly string[];
  /** The one that is meant where nothing else says which: that of the page, or of the only size there is room for. */
  now?: string;
}
type Place = { left: number; top: number; width: number; height: number };

export const isSeen = (node: Element) => node.checkVisibility({ opacityProperty: true, visibilityProperty: true });
const rootIn = (frame: Element | null) => frame?.querySelector(".host")?.shadowRoot ?? undefined;
const drawnIn = (root: ShadowRoot | undefined) => [...(root?.querySelectorAll<HTMLElement>("[data-at]") ?? [])];

/** The smallest part under this place of the window, of those that are meant. */
export function under(
  frame: Element | null,
  x: number,
  y: number,
  isMeant: (node: HTMLElement) => boolean = () => true,
): HTMLElement | undefined {
  let found: { node: HTMLElement; size: number } | undefined;
  for (const node of drawnIn(rootIn(frame))) {
    const { left, top, width, height } = node.getBoundingClientRect();
    if (x < left || y < top || x > left + width || y > top + height || width * height === 0) continue;
    if ((!found || width * height <= found.size) && isMeant(node) && isSeen(node))
      found = { node, size: width * height };
  }
  return found?.node;
}

/** The same in whichever size is there. */
export function partUnder(x: number, y: number): string | undefined {
  const frame = document.elementFromPoint(x, y)?.closest("[data-size-of]");
  return frame ? under(frame, x, y)?.dataset.at : undefined;
}

/** All of a shared part stands where that one does: then it is the outermost of them. */
const wholeOf = (node: HTMLElement): HTMLElement => {
  const outer = node.parentElement?.closest<HTMLElement>("[data-at]");
  return outer && outer.dataset.at === node.dataset.at ? wholeOf(outer) : node;
};
const titleOf = (widget: Widget, at: string) => {
  const part = partAt(widget, at);
  return part ? nameOf(part.spec) : (KINDS[at.slice(FROM_SCRIPT.length)] ?? "");
};

/** One card with the widget as it is here, saved or not. */
function useOne(name: string, widget: Widget, { worn }: Seat, card: Card, { width, height }: Size): Drawn | undefined {
  const screen = useMemo(() => oneCard(worn, card, width, height), [worn, card, width, height]);
  const drawn = useDrawn(screen, PLAIN);
  return useMemo(
    () => drawn && { ...drawn, own: { ...drawn.own, gone: [], widgets: { ...drawn.own.widgets, [name]: widget } } },
    [drawn, name, widget],
  );
}

interface ViewProps {
  which: Which;
  title: string;
  /** When it works. */
  caption: string;
  /** Such as `mine/desk`. */
  on: string;
  name: string;
  /** As it is drawn, with its shared parts filled in. */
  widget: Widget;
  /** The same as its file has it. */
  raw: Widget;
  seat: Seat;
  card: Card;
  size: Size;
  k: number;
  place: { left: number; top: number } | undefined;
  /** Which of its arrangements it has in this size. */
  arrangement: string | undefined;
  chosen: string | undefined;
  /** Where something that is dragged would go. */
  target: string | undefined;
  /** The pointer came down on it, or beside every part. */
  onHold: (at: string | undefined, event: PointerEvent) => void;
  onSeen: (which: Which, seen: readonly Seen[]) => void;
}

/** The widget in one size. A press chooses a part of it, and what is chosen has a line round it wherever it is drawn. */
function View(props: ViewProps) {
  const { which, title, caption, on, name, widget, raw, seat, card, size, k, place, arrangement } = props;
  const { chosen, target, onHold, onSeen } = props;
  const drawn = useOne(name, widget, seat, card, size);
  const frame = useRef<HTMLDivElement>(null);
  const [isTooSmall, setTooSmall] = useState(false);
  const [over, setOver] = useState<{ title: string; at: Place }>();
  const [lines, setLines] = useState<{ chosen: readonly Place[]; target: readonly Place[] }>({
    chosen: [],
    target: [],
  });

  const placeOf = useCallback((node: Element): Place => {
    const [own, box] = [node.getBoundingClientRect(), (frame.current as Element).getBoundingClientRect()];
    const [left, top] = [Math.max(own.left, box.left), Math.max(own.top, box.top)];
    const [right, bottom] = [Math.min(own.right, box.right), Math.min(own.bottom, box.bottom)];
    return { left: left - box.left, top: top - box.top, width: right - left, height: bottom - top };
  }, []);
  const look = useCallback(() => {
    const all = drawnIn(rootIn(frame.current)).filter(isSeen);
    const placed = (at: string | undefined) =>
      at === undefined
        ? []
        : all
            .flatMap((node) => (node.dataset.at === at && wholeOf(node) === node ? [placeOf(node)] : []))
            .filter((p) => p.width > 0 && p.height > 0);
    const next = { chosen: placed(chosen), target: placed(target) };
    setLines((now) => (JSON.stringify(now) === JSON.stringify(next) ? now : next));
    const depthOf = (node: Element): number => {
      const outer = node.parentElement?.closest("[data-at]");
      return outer ? depthOf(outer) + 1 : 0;
    };
    const isScript = widget.script !== undefined;
    onSeen(
      which,
      all.map((node) => ({ at: node.dataset.at as string, depth: isScript ? depthOf(node) : 0 })),
    );
  }, [chosen, target, placeOf, onSeen, which, widget]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: with another size or widget everything is somewhere else.
  useLayoutEffect(look, [look, drawn, k, size]);
  const isThere = drawn !== undefined;
  // Its sizes are found after a change. A value can also make a text longer, or bring rows, without another size.
  // biome-ignore lint/correctness/useExhaustiveDependencies: what is watched is there once it is drawn.
  useEffect(() => {
    const node = frame.current;
    let next = 0;
    const soon = () => {
      cancelAnimationFrame(next);
      next = requestAnimationFrame(look);
    };
    const hear = (event: Event) => {
      setTooSmall((event as CustomEvent<{ isTooSmall: boolean }>).detail.isTooSmall);
      soon();
    };
    node?.addEventListener(FITTED, hear);
    const root = rootIn(node);
    const observer = new MutationObserver(soon);
    if (root) observer.observe(root, { subtree: true, childList: true, characterData: true });
    return () => {
      node?.removeEventListener(FITTED, hear);
      observer.disconnect();
      cancelAnimationFrame(next);
    };
  }, [look, isThere]);

  const { width, height } = size;
  const outline = (place: Place, i: number, className: string | undefined) => (
    <div key={`${className} ${i}`} className={className} style={place} />
  );
  return (
    <figure className={styles.view} style={{ ...place, width: width * k }}>
      <div
        ref={frame}
        className={styles.frame}
        data-size-of={which}
        style={{ width: width * k, height: height * k, "--k": k } as CSSProperties}
        onPointerMove={({ clientX, clientY, buttons }) => {
          const node = buttons === 0 ? under(frame.current, clientX, clientY) : undefined;
          const next = node && { title: titleOf(raw, node.dataset.at as string), at: placeOf(wholeOf(node)) };
          setOver((now) => (JSON.stringify(now) === JSON.stringify(next) ? now : next));
        }}
        onPointerLeave={() => setOver(undefined)}
        onPointerDown={(event) =>
          event.button === 0 && onHold(under(frame.current, event.clientX, event.clientY)?.dataset.at, event)
        }
      >
        <div className={styles.inside}>{drawn && <Drawing name={on} drawn={drawn} hears />}</div>
        {over && (
          <div className={styles.under} style={over.at}>
            <span className={over.at.top < 22 ? `${styles.name} ${styles.low}` : styles.name}>{over.title}</span>
          </div>
        )}
        {lines.chosen.map((place, i) => outline(place, i, styles.chosen))}
        {lines.target.map((place, i) => outline(place, i, styles.target))}
      </div>
      <figcaption className={styles.caption} data-too-small={isTooSmall || undefined}>
        <span>{isTooSmall ? `${title}: too small` : caption}</span>
        <small>
          {`${Math.round(width)} × ${Math.round(height)}`}
          {widget.layouts && arrangement && `, ${calledOf(arrangement)}`}
        </small>
      </figcaption>
    </figure>
  );
}

/** Tries the sizes from the least that the widget says of itself, unseen, until one works in this theme. */
function Probe({
  on,
  name,
  widget,
  seat,
  card,
  onFound,
}: Pick<ViewProps, "on" | "name" | "widget" | "seat" | "card"> & { onFound: (size: Size) => void }) {
  const { small, usual } = useMemo(() => sizesOf(widget), [widget]);
  const [steps, setSteps] = useState(0);
  const size = useMemo(() => grown(small, usual, steps), [small, usual, steps]);
  const drawn = useOne(name, widget, seat, card, size);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const node = box.current;
    const hear = (event: Event) => {
      const { isTooSmall } = (event as CustomEvent<{ isTooSmall: boolean }>).detail;
      if (isTooSmall && steps < STEPS) setSteps(steps + 1);
      else onFound(size);
    };
    node?.addEventListener(FITTED, hear);
    return () => node?.removeEventListener(FITTED, hear);
  }, [steps, size, onFound]);
  return (
    <div ref={box} className={styles.probe} aria-hidden="true">
      {drawn && <Drawing name={on} drawn={drawn} />}
    </div>
  );
}

/** The last one that stayed for a while. */
function useStill<T>(now: T): T {
  const [still, setStill] = useState(now);
  useEffect(() => {
    const timer = setTimeout(() => setStill(() => now), REST);
    return () => clearTimeout(timer);
  }, [now]);
  return still;
}

interface Laid {
  k: number;
  /** Where the top left of each is. */
  at: readonly { left: number; top: number }[];
}

/** How large a row can be shown so that all of it, with what is written under each, is no wider than this. */
function besides(row: readonly Size[], width: number): number {
  const left = width - GAP * (row.length - 1);
  const go = (wide: readonly Size[]): number => {
    const k = (left - WORDS * (row.length - wide.length)) / wide.reduce((sum, one) => sum + one.width, 0);
    const still = wide.filter((one) => one.width * k >= WORDS);
    return still.length === wide.length || still.length === 0 ? k : go(still);
  };
  return go(row);
}

/** How much smaller they are shown, and where: side by side, in two rows or below each other, whichever lets them be larger. */
function arranged(room: Size, sizes: readonly Size[]): Laid {
  const high = (row: readonly Size[]) => Math.max(...row.map(({ height }) => height));
  const largest = (rows: readonly (readonly Size[])[]) =>
    Math.min(
      1,
      ...rows.map((row) => besides(row, room.width)),
      (room.height - (GAP + UNDER) * rows.length + GAP) / rows.reduce((sum, row) => sum + high(row), 0),
    );
  const isColumn = sizes.length > 2 && room.width < NARROW;
  const ways = [
    [sizes],
    ...(sizes.length > 2 ? [[sizes.slice(0, 2), sizes.slice(2)]] : []),
    ...(isColumn ? [sizes.map((size) => [size])] : []),
  ];
  const [rows = []] = ways.toSorted((a, b) => largest(b) - largest(a));
  const k = Math.max(0.05, largest(rows));
  let top = (room.height - rows.reduce((sum, row) => sum + high(row) * k + UNDER + GAP, -GAP)) / 2;
  const at = rows.flatMap((row) => {
    const wide = row.map(({ width }) => Math.max(width * k, row.length > 1 ? WORDS : 0));
    let left = (room.width - wide.reduce((sum, one) => sum + one + GAP, -GAP)) / 2;
    const own = row.map(({ height }, i) => {
      const place = { left, top: top + ((high(row) - height) * k) / 2 };
      left += (wide[i] ?? 0) + GAP;
      return place;
    });
    top += high(row) * k + UNDER + GAP;
    return own;
  });
  return { k, at };
}

/** As the widget is while what it waits for isn't there. */
const waiting = (widget: Widget): Widget => ({ ...widget, needs: "set.nothing-is-called-this" });

interface Props
  extends Pick<ViewProps, "on" | "name" | "widget" | "raw" | "seat" | "card" | "chosen" | "target" | "onHold"> {
  /** All that is drawn now, in any of the sizes, and which arrangement each of them shows. */
  onSeen: (seen: readonly Seen[], arranged: Arranged) => void;
  /** The sizes show what it says when there is nothing. */
  isIdle: boolean;
  /** Over the sizes, and under them. */
  before?: ReactNode;
  children?: ReactNode;
}

export function Canvas({ onSeen, isIdle, before, children, ...view }: Props) {
  const { widget, seat, card } = view;
  const drawn = useMemo(() => (isIdle ? waiting(widget) : widget), [isIdle, widget]);
  const [least, setLeast] = useState<Size>(() => sizesOf(widget).small);
  const still = useStill(widget);
  const stillCard = useStill(card);
  const tried = useRef(0);
  // Another widget, card or theme begins from the least again.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a number for each of these.
  const round = useMemo(() => ++tried.current, [still, stillCard, seat.worn]);
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState<Size>();
  const [which, setWhich] = useState<Which>("page");
  useLayoutEffect(() => {
    const node = box.current as HTMLElement;
    const look = () => setRoom({ width: node.clientWidth, height: node.clientHeight });
    look();
    const observer = new ResizeObserver(look);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const { width, height, on } = seat;
  const all = useMemo(() => {
    const page = { width, height };
    return [
      { which: "small", title: "Smallest", caption: "Minimum size", size: least },
      { which: "page", title: on ? "On your page" : "Usual", caption: on ? "On your page" : "Usual", size: page },
      { which: "large", title: "Large", caption: "Large", size: largeOf(page) },
    ] as const;
  }, [width, height, on, least]);
  const { names, readers } = useFormAround();
  const together = useMemo(
    () =>
      room &&
      arranged(
        room,
        all.map(({ size }) => size),
      ),
    [room, all],
  );
  const isNarrow = room !== undefined && together !== undefined && room.width < NARROW && together.k < SMALLEST;
  // Its room and its settings say which, and not what is drawn: with nothing to show no part of it is.
  const arrangements = useMemo((): Arranged => {
    const of = (size: Size) => readers.once((look) => arrange(widget, card, size, names, look))?.name;
    const by = Object.fromEntries(all.map((one) => [one.which, of(one.size)])) as Arranged["by"];
    const now = by[isNarrow ? which : "page"];
    return { by, now, shown: (isNarrow ? [now] : Object.values(by)).filter((one) => one !== undefined) };
  }, [all, widget, card, names, readers, isNarrow, which]);
  const shown = isNarrow ? all.filter((one) => one.which === which) : all;
  const laid =
    room && isNarrow
      ? arranged(
          room,
          shown.map(({ size }) => size),
        )
      : together;

  const seen = useRef(new Map<Which, readonly Seen[]>());
  const told = useRef("");
  const tell = useCallback(
    (from: Which, now: readonly Seen[]) => {
      seen.current.set(from, now);
      // What isn't there any more shows nothing.
      const there = [...seen.current].filter(([one]) => !isNarrow || one === which).flatMap(([, all]) => all);
      const every = [...new Map(there.map((one) => [one.at, one])).values()];
      // What a script draws has no place, so there it is what one of the sizes shows.
      const next = widget.script ? now : every;
      const text = JSON.stringify([next, arrangements]);
      if (text === told.current) return;
      told.current = text;
      onSeen(next, arrangements);
    },
    [onSeen, widget, arrangements, isNarrow, which],
  );
  return (
    <div className={styles.canvas}>
      {before}
      <div ref={box} className={styles.sizes}>
        {laid &&
          shown.map((one, i) => (
            <View
              key={one.which}
              {...view}
              {...one}
              widget={drawn}
              k={laid.k}
              place={laid.at[i]}
              arrangement={arrangements.by[one.which]}
              onSeen={tell}
            />
          ))}
      </div>
      <Probe key={round} {...view} widget={still} card={stillCard} onFound={setLeast} />
      <div className={styles.bar}>
        {isNarrow && (
          <Segments
            label="Size"
            options={all.map((one) => ({ value: one.which, title: one.title }))}
            value={which}
            onValue={setWhich}
          />
        )}
        {children}
      </div>
    </div>
  );
}

/** Where the chosen part is: what it lies in, from the outside. */
export function Trail({ line, onChoose }: { line: readonly Part[]; onChoose: (at: string) => void }) {
  return (
    <nav className={styles.trail} aria-label="Part position">
      {line.length === 0 && <span>Select a part to edit or drag it. Click again to select its container.</span>}
      {line.map(({ at, spec }, i) => (
        <span key={at}>
          {i > 0 && <i aria-hidden="true">›</i>}
          <button type="button" aria-current={i === line.length - 1 || undefined} onClick={() => onChoose(at)}>
            {nameOf(spec)}
          </button>
        </span>
      ))}
    </nav>
  );
}
