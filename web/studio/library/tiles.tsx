import { type KeyboardEvent, type MouseEvent, type ReactNode, useRef, useState } from "react";
import { Icon } from "../../ui/icon.tsx";
import type { File } from "./files.ts";
import { Preview } from "./picture.tsx";
import styles from "./tiles.module.css";
import { count, sizeOf } from "./words.ts";

interface Props {
  label: string;
  files: File[];
  chosen: ReadonlySet<string>;
  onChoose: (names: string[]) => void;
  /** Left out: nothing is deleted here. */
  onDelete?: () => void;
}

/** So many places, as they are counted in the list: a page, or something that isn't a screen. */
export const placesOf = ({ uses }: File) =>
  uses.reduce((sum, { pages = [], everywhere }) => sum + Math.max(pages.length + (everywhere ? 1 : 0), 1), 0);

function about(file: File): ReactNode {
  if (file.problem) return <b>Can't be used</b>;
  const places = placesOf(file);
  return places === 0 ? "Not used" : count(places, "place");
}

/**
 * The files as small pictures. A press chooses one, with Ctrl one more, with Shift all up to it. The arrow keys go from one to the next:
 * Tab leads to one of them and then on.
 */
export function Tiles({ label, files, chosen, onChoose, onDelete }: Props) {
  const box = useRef<HTMLUListElement>(null);
  const [at, setAt] = useState<string>();
  const names = files.map(({ name }) => name);
  const first = at && names.includes(at) ? at : (names.find((name) => chosen.has(name)) ?? names[0]);
  const tiles = () => [...(box.current?.querySelectorAll<HTMLElement>("[data-name]") ?? [])];

  const turn = (name: string) => {
    const next = new Set(chosen);
    if (!next.delete(name)) next.add(name);
    onChoose([...next]);
  };
  const press = (name: string, { ctrlKey, shiftKey }: MouseEvent) => {
    setAt(name);
    if (ctrlKey) return turn(name);
    if (!shiftKey || !first) return onChoose([name]);
    const [from, to] = [names.indexOf(first), names.indexOf(name)].sort((a, b) => a - b) as [number, number];
    onChoose([...new Set([...chosen, ...names.slice(from, to + 1)])]);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey) return;
    if (event.ctrlKey && event.key.toLowerCase() === "a") {
      event.preventDefault();
      return onChoose(names);
    }
    if (event.key === "Delete" && chosen.size > 0) return onDelete?.();
    if (event.key === "Escape" && chosen.size > 0) return onChoose([]);
    const all = tiles();
    const now = all.findIndex((tile) => tile.contains(event.target as Node));
    const top = all[0]?.offsetTop;
    const wide =
      Math.max(
        all.findIndex((tile) => tile.offsetTop !== top),
        0,
      ) || all.length;
    const steps = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: wide, ArrowUp: -wide }[event.key];
    const to = steps === undefined ? { Home: 0, End: all.length - 1 }[event.key] : now + steps;
    if (to === undefined) return;
    event.preventDefault();
    const next = all[to];
    if (!next) return;
    setAt(next.dataset.name);
    next.querySelector("button")?.focus();
  };
  return (
    <ul ref={box} className={styles.tiles} aria-label={label} onKeyDown={onKeyDown}>
      {files.map((file) => {
        const { name } = file;
        const tab = name === first ? 0 : -1;
        const isOn = chosen.has(name);
        return (
          <li key={name} data-name={name} className={styles.tile}>
            <button type="button" tabIndex={tab} aria-pressed={isOn} onClick={(event) => press(name, event)}>
              <Preview file={file} />
              <span className={styles.name}>{name}</span>
              <small>
                <span>{file.width ? `${file.width} × ${file.height}` : sizeOf(file.bytes)}</span>
                <span>{about(file)}</span>
              </small>
            </button>
            <input
              type="checkbox"
              tabIndex={tab}
              aria-label={`Select ${name}`}
              checked={isOn}
              onChange={() => {
                setAt(name);
                turn(name);
              }}
            />
          </li>
        );
      })}
    </ul>
  );
}

/** One that is not a file: a template, a theme or a widget. */
export function Thing(props: { title: string; about: string; on: boolean; onChoose: () => void; children: ReactNode }) {
  return (
    <li className={styles.tile}>
      <button type="button" aria-pressed={props.on} onClick={props.onChoose}>
        <span className={styles.drawn}>{props.children}</span>
        <span className={styles.name}>{props.title}</span>
        <small>{props.about}</small>
      </button>
    </li>
  );
}

export const Things = ({ label, children }: { label: string; children: ReactNode }) => (
  <ul className={`${styles.tiles} ${styles.wide}`} aria-label={label}>
    {children}
  </ul>
);

/** Said over the middle while files are held over the window. */
export const DropHere = ({ children }: { children: ReactNode }) => (
  <div className={styles.drop}>
    <div>
      <Icon name="upload" />
      <b>Drop them to add them</b>
      <span>{children}</span>
    </div>
  </div>
);
