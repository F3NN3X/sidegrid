import { type KeyboardEvent, type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import styles from "./font.module.css";
import { type Letters, Sample } from "./sample.tsx";

export interface Row {
  id: string;
  title: string;
  /** Short, at its end. */
  about: string;
  letters?: Letters;
}

/** So many are in the page at first, and so many more each time. */
const SOME = 100;

interface Props {
  label: string;
  rows: Row[];
  chosen: string | undefined;
  onChoose: (id: string) => void;
  none: ReactNode;
}

/** Fonts by their names, each in its own letters where those are here. Tab leads to one of them, and the arrows go on from there. */
export function Rows({ label, rows, chosen, onChoose, none }: Props) {
  const [most, setMost] = useState(SOME);
  const list = useRef<HTMLDivElement>(null);
  const at = rows.findIndex(({ id }) => id === chosen);
  // The one that is chosen can be far down.
  const shown = rows.slice(0, Math.max(most, at + 1));
  const first = at < 0 ? shown[0]?.id : chosen;
  /** How many there were when more were asked for: the keys go on at the first that came. */
  const before = useRef<number>(undefined);
  useLayoutEffect(() => {
    if (before.current === undefined) return;
    list.current?.querySelectorAll<HTMLElement>('[role="radio"]')[before.current]?.focus();
    before.current = undefined;
  });
  useLayoutEffect(() => {
    list.current?.querySelector('[aria-checked="true"]')?.scrollIntoView({ block: "nearest" });
  }, []);
  const onKeyDown = (event: KeyboardEvent) => {
    const by = { ArrowDown: 1, ArrowUp: -1, ArrowRight: 1, ArrowLeft: -1 }[event.key];
    const all = [...(list.current?.querySelectorAll<HTMLElement>('[role="radio"]') ?? [])];
    const now = all.indexOf(event.target as HTMLElement);
    if (by === undefined || now < 0) return;
    event.preventDefault();
    const next = all[now + by];
    next?.focus();
    next?.click();
  };
  if (rows.length === 0) return <div className={styles.none}>{none}</div>;
  const left = rows.length - shown.length;
  return (
    <div ref={list} className={styles.rows} role="radiogroup" aria-label={label} onKeyDown={onKeyDown}>
      {shown.map(({ id, title, about, letters }) => (
        // biome-ignore lint/a11y/useSemanticElements: a radio button of the browser can't have words in a font of its own in it.
        <button
          key={id}
          type="button"
          role="radio"
          aria-checked={id === chosen}
          aria-label={`${title}, ${about}`}
          tabIndex={id === first ? 0 : -1}
          onClick={() => onChoose(id)}
        >
          <Sample of={letters}>{title}</Sample>
          <small>{about}</small>
        </button>
      ))}
      {left > 0 && (
        <Button
          onClick={() => {
            before.current = shown.length;
            setMost(shown.length + SOME);
          }}
        >{`Show more of the other ${left}`}</Button>
      )}
    </div>
  );
}
