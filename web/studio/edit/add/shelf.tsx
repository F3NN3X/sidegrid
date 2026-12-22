import { type KeyboardEvent, type PointerEvent, type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Pop } from "../../../ui/pop.tsx";
import type { Around } from "../../draw/around.ts";
import styles from "./add.module.css";

export interface Found {
  /** Such as `sidegrid/cpu`. */
  name: string;
  title: string;
  about?: string;
}

/** Those that can be used, by their titles. */
function listOf(widgets: Around["widgets"]): Found[] {
  const all = [...widgets.values()].flatMap(({ name, doc }) =>
    doc ? [{ name, title: doc.title, about: doc.about }] : [],
  );
  return all.sort((a, b) => a.title.localeCompare(b.title) || a.name.localeCompare(b.name));
}

/** Those with all of these words, first the ones that have them in their title. */
function search(all: Found[], asked: string): Found[] {
  const words = asked.toLowerCase().split(/\s+/).filter(Boolean);
  const has = (text: string) => words.every((word) => text.toLowerCase().includes(word));
  const titled = all.filter(({ title }) => has(title));
  return [
    ...titled,
    ...all.filter((one) => !titled.includes(one) && has(`${one.title} ${one.about ?? ""} ${one.name}`)),
  ];
}

interface Props {
  by: Element;
  widgets: Around["widgets"];
  onChoose: (widget: Found) => void;
  onDrag: (widget: Found, event: PointerEvent) => void;
  onClose: () => void;
  /** What there is to say of the one that was chosen. */
  children?: ReactNode;
}

/** All widgets there are, with a search. */
export function Shelf({ by, widgets, onChoose, onDrag, onClose, children }: Props) {
  const [asked, ask] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const all = useMemo(() => listOf(widgets), [widgets]);
  const found = useMemo(() => search(all, asked), [all, asked]);
  useEffect(() => box.current?.querySelector("input")?.focus(), []);
  const typed = (event: KeyboardEvent) => {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const field = box.current?.querySelector("input");
    if (event.key === "Enter" && event.target === field && found[0]) {
      event.preventDefault();
      return onChoose(found[0]);
    }
    if (!by) return;
    event.preventDefault();
    // Up from the first one is the search again.
    const stops = [field, ...(box.current?.querySelectorAll<HTMLElement>("li > button") ?? [])];
    const at = stops.indexOf(document.activeElement as HTMLInputElement);
    stops[Math.max(0, Math.min(stops.length - 1, at + by))]?.focus();
  };
  return (
    <Pop by={by} onClose={onClose} role="dialog" aria-label="Add a widget" className={styles.pop} onKeyDown={typed}>
      <div ref={box} className={styles.shelf}>
        <Text
          type="search"
          aria-label="Search widgets"
          placeholder="Search widgets"
          value={asked}
          onChange={(event) => ask(event.target.value)}
        />
        {children && <Note kind="alert">{children}</Note>}
        {found.length === 0 && <p className={styles.none}>No widget is called that.</p>}
        <ul>
          {found.map((one) => (
            <li key={one.name}>
              <button type="button" onClick={() => onChoose(one)} onPointerDown={(event) => onDrag(one, event)}>
                <b>{one.title}</b>
                {one.about && <small>{one.about}</small>}
              </button>
            </li>
          ))}
        </ul>
      </div>
    </Pop>
  );
}
