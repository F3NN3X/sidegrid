import {
  type KeyboardEvent,
  memo,
  type PointerEvent,
  type ReactNode,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Text } from "../../../ui/field.tsx";
import type { Found } from "./found.ts";
import styles from "./list.module.css";
import { type Reads, useNow, useReads } from "./now.ts";

/** How high a line is, in px, and how many are drawn over and under those that are seen. */
const [HIGH, MORE] = [44, 4];

/** None is a line too, with no value behind it. */
type Line = Found | { id: ""; label: string };

interface Props {
  /** Those that fit what is typed. */
  found: readonly Found[];
  asked: string;
  onAsk: (asked: string) => void;
  chosen?: string;
  /** What none is called. Left out: one has to be chosen. */
  none?: string;
  /** What is said where none is left. */
  empty?: ReactNode;
  /** Undefined: none. */
  onChoose: (value: Found | undefined) => void;
  /** A line can be dragged away: over the page with a mouse, and to its side with a finger. */
  onDrag?: (value: Found, event: PointerEvent) => void;
}

/** Values with what they are now, and a search. The keys go through them while the search has the focus. Only those in view are drawn. */
export function ValueList({ found, asked, onAsk, chosen, none, empty, onChoose, onDrag }: Props) {
  const [at, setAt] = useState(0);
  const [seen, setSeen] = useState({ from: 0, to: 12 });
  const list = useRef<HTMLDivElement>(null);
  const reads = useReads();
  const id = useId();
  const lines: readonly Line[] = none !== undefined && !asked ? [{ id: "", label: none }, ...found] : found;
  const look = () => {
    const { scrollTop, clientHeight } = list.current as HTMLDivElement;
    const from = Math.max(0, Math.floor(scrollTop / HIGH) - MORE);
    const to = Math.ceil((scrollTop + clientHeight) / HIGH) + MORE;
    setSeen((before) => (before.from === from && before.to === to ? before : { from, to }));
  };
  useLayoutEffect(() => {
    // It gets its height when what it is in opens, and with fewer lines it can be further up.
    const observer = new ResizeObserver(look);
    observer.observe(list.current as HTMLDivElement);
    return () => observer.disconnect();
  });
  const on = Math.min(at, lines.length - 1);
  const go = (to: number) => {
    const next = Math.max(0, Math.min(lines.length - 1, to));
    setAt(next);
    const box = list.current as HTMLDivElement;
    const top = next * HIGH;
    if (top < box.scrollTop) box.scrollTop = top;
    else if (top + HIGH > box.scrollTop + box.clientHeight) box.scrollTop = top + HIGH - box.clientHeight;
    look();
  };
  const choose = (line: Line) => onChoose("type" in line ? line : undefined);
  const onKeyDown = (event: KeyboardEvent) => {
    const to = { ArrowDown: on + 1, ArrowUp: on - 1, PageDown: on + 8, PageUp: on - 8 }[event.key];
    if (to !== undefined) go(to);
    else if (event.key === "Enter" && lines[on]) choose(lines[on]);
    else return;
    event.preventDefault();
  };
  return (
    <div className={styles.values}>
      <Text
        type="search"
        role="combobox"
        aria-label="Search the values"
        aria-expanded="true"
        aria-controls={id}
        aria-activedescendant={lines[on] && `${id}-${on}`}
        placeholder="Search the values"
        value={asked}
        onChange={({ target }) => {
          onAsk(target.value);
          setAt(0);
          (list.current as HTMLDivElement).scrollTop = 0;
        }}
        onKeyDown={onKeyDown}
      />
      {found.length === 0 && (
        <p className={styles.none}>
          No value has this in its name. Those of something that is switched off aren't here now.
        </p>
      )}
      {found.length === 0 && empty}
      <div
        ref={list}
        id={id}
        role="listbox"
        aria-label="Values"
        tabIndex={-1}
        className={onDrag ? `${styles.list} ${styles.drags}` : styles.list}
        onScroll={look}
        // The search keeps the focus, and with it the keys.
        onMouseDown={(event) => event.preventDefault()}
      >
        <div role="presentation" style={{ height: lines.length * HIGH }}>
          {lines.slice(seen.from, seen.to).map((line, i) => {
            const n = seen.from + i;
            return (
              // biome-ignore lint/a11y/useFocusableInteractive: the search keeps the focus, and says which one the keys are on.
              // biome-ignore lint/a11y/useKeyWithClickEvents: the search hears the keys.
              <div
                key={line.id}
                id={`${id}-${n}`}
                role="option"
                aria-selected={line.id === chosen}
                aria-setsize={lines.length}
                aria-posinset={n + 1}
                data-at={n === on || undefined}
                data-tip={line.id || undefined}
                style={{ top: n * HIGH }}
                // Not when the lines go by under a pointer that stands still.
                onPointerMove={(event) => n !== on && (event.movementX || event.movementY) && setAt(n)}
                onPointerDown={(event) => "type" in line && onDrag?.(line, event)}
                onClick={() => choose(line)}
              >
                {"type" in line ? <Told line={line} reads={reads} /> : <span>{line.label}</span>}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

/** What it is called, what it is now, and where it is from. Drawn again only when that is something else. */
const Told = memo(function Told({ line, reads }: { line: Found; reads: Reads }) {
  const live = useNow(line.id, reads);
  const now = line.now ?? live;
  const isNone = line.isAway || now === "";
  return (
    <>
      <span className={isNone ? styles.away : undefined}>{line.label}</span>
      <span className={isNone ? `${styles.now} ${styles.away}` : styles.now}>
        {line.isAway ? "Not there" : now || (isNone && "Nothing now")}
      </span>
      <small>{line.from}</small>
    </>
  );
});
