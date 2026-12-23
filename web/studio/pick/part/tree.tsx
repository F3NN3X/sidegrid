import { type KeyboardEvent, type PointerEvent, useEffect, useMemo, useRef } from "react";
import type { Widget } from "../../../formats/types.ts";
import { isPlain } from "../../frame/keys/list.ts";
import { FROM_SCRIPT, KINDS, nameOf, partsOf } from "./parts.ts";
import styles from "./tree.module.css";
import { useSaid } from "./words.ts";

/** A part that is drawn from a script stands nowhere in the file. */
export interface Seen {
  at: string;
  depth: number;
}

interface Props {
  widget: Widget;
  label?: string;
  chosen: string | undefined;
  seen: readonly Seen[];
  onChoose: (at: string) => void;
  /** On to what can be said of the chosen one. */
  onEnter: () => void;
  /** The pointer came down on one: it can be taken along. */
  onHold: (at: string, event: PointerEvent) => void;
}

/** Every part of the widget, also those that show nothing now. The keys go through them. */
export function Tree({ widget, label = "Parts of the widget", chosen, seen, onChoose, onEnter, onHold }: Props) {
  const own = useRef<HTMLDivElement>(null);
  const said = useSaid(widget);
  const parts = partsOf(widget);
  const isShown = useMemo(() => new Set(seen.map(({ at }) => at)), [seen]);
  const hasSeveral = parts.filter(({ of }) => of).length > 1;
  const lines = useMemo(
    () => parts.map(({ at, spec, depth, of }) => ({ at, depth, of, title: nameOf(spec), says: said(spec) })),
    [parts, said],
  );
  useEffect(() => {
    if (chosen === undefined) return;
    const line = own.current?.querySelector<HTMLElement>(`[data-line="${CSS.escape(chosen)}"]`);
    line?.scrollIntoView({ block: "nearest" });
  }, [chosen]);
  const first = lines.some(({ at }) => at === chosen) ? chosen : lines[0]?.at;
  const onKeyDown = (event: KeyboardEvent) => {
    if (!isPlain(event)) return;
    const now = lines.findIndex(({ at }) => at === (event.target as HTMLElement).dataset.line);
    const depth = lines[now]?.depth ?? 0;
    const up = lines.slice(0, Math.max(now, 0)).findLast((line) => line.depth < depth)?.at;
    const to = {
      ArrowDown: lines[now + 1]?.at,
      ArrowUp: lines[now - 1]?.at,
      ArrowLeft: up,
      ArrowRight: (lines[now + 1]?.depth ?? 0) > depth ? lines[now + 1]?.at : undefined,
      Home: lines[0]?.at,
      End: lines.at(-1)?.at,
    }[event.key];
    if (event.key === "Enter" && chosen !== undefined) {
      event.preventDefault();
      return onEnter();
    }
    if (to === undefined) return;
    event.preventDefault();
    onChoose(to);
    own.current?.querySelector<HTMLElement>(`[data-line="${CSS.escape(to)}"]`)?.focus();
  };
  if (widget.script)
    return (
      <ul className={styles.tree} aria-label="Parts that its script shows">
        {seen.map(({ at, depth }, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: a script says nothing else of them.
          <li key={i} className={styles.line} style={{ paddingLeft: 10 + depth * 14 }}>
            <span>{KINDS[at.slice(FROM_SCRIPT.length)] ?? "Something"}</span>
          </li>
        ))}
      </ul>
    );
  return (
    <div ref={own} className={styles.tree} role="tree" aria-label={label} tabIndex={-1} onKeyDown={onKeyDown}>
      {lines.map(({ at, depth, of, title, says }) => (
        <button
          key={at}
          type="button"
          role="treeitem"
          aria-level={depth + 1}
          aria-selected={at === chosen}
          tabIndex={at === first ? 0 : -1}
          data-line={at}
          data-away={!isShown.has(at) || undefined}
          data-tip={[says, !isShown.has(at) && "It shows nothing now"].filter(Boolean).join(". ") || undefined}
          className={styles.line}
          style={{ paddingLeft: 10 + Math.min(depth, 9) * 14 }}
          onPointerDown={(event) => event.button === 0 && onHold(at, event)}
          onClick={() => onChoose(at)}
        >
          {of && hasSeveral && <small className={styles.of}>{of}</small>}
          <span>{title}</span>
          {says && <small>{says}</small>}
        </button>
      ))}
    </div>
  );
}
