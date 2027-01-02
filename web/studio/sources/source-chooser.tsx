import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Text } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Pop } from "../../ui/pop.tsx";
import opener from "../pick/opener.module.css";
import { finds } from "./search.tsx";
import styles from "./source-chooser.module.css";

export interface Offered {
  /** Empty: all of them. */
  id: string;
  title: string;
  /** The name it came with, when the user calls it something else. */
  given?: string;
  /** How many values it has. */
  count: number;
  /** Its values aren't offered where one is chosen for a card. */
  isHidden?: boolean;
}

const ALL = "All sources";
/** So many letters have room in the list, and so many beside the note that it is hidden, or on the button in the smallest window. What is longer is said whole under the pointer. */
const [FITS, FITS_LITTLE] = [24, 12];
const tipOf = (title: string, room: number) => (title.length > room ? title : undefined);

interface ListProps {
  sources: readonly Offered[];
  chosen: string;
  onChoose: (id: string) => void;
}

/** All of them with how many values each has, and a search. The keys go through them while the search has the focus. */
function List({ sources, chosen, onChoose }: ListProps) {
  const [typed, setTyped] = useState("");
  const isFound = finds(typed);
  const found = sources.filter(({ id, title, given }) => isFound(title, given, id));
  const [at, setAt] = useState(() => sources.findIndex(({ id }) => id === chosen));
  const on = Math.max(0, Math.min(at, found.length - 1));
  const list = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const id = useId();
  /** The one that the keys are on is in view. Not when the pointer leads to it: the list would move under that. */
  const show = (at: number) => list.current?.children[at]?.scrollIntoView({ block: "nearest" });
  // Not before it is open: what can't be seen takes no focus.
  // biome-ignore lint/correctness/useExhaustiveDependencies: where it is when it opens.
  useEffect(() => {
    field.current?.focus();
    show(on);
  }, []);
  const choose = (id: string) => {
    // First the focus goes back to where it was.
    list.current?.closest<HTMLElement>("[popover]")?.hidePopover();
    onChoose(id);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const to = { ArrowDown: on + 1, ArrowUp: on - 1, PageDown: on + 8, PageUp: on - 8 }[event.key];
    if (to !== undefined) {
      const next = Math.max(0, Math.min(found.length - 1, to));
      setAt(next);
      show(next);
    } else if (event.key === "Enter" && found[on]) choose(found[on].id);
    else return;
    event.preventDefault();
  };
  return (
    <>
      <Text
        ref={field}
        type="search"
        role="combobox"
        aria-label="Search sources"
        aria-expanded="true"
        aria-controls={id}
        aria-activedescendant={found[on] && `${id}-${on}`}
        placeholder="Search sources"
        value={typed}
        onChange={({ target }) => {
          setTyped(target.value);
          setAt(0);
          if (list.current) list.current.scrollTop = 0;
        }}
        onKeyDown={onKeyDown}
      />
      {found.length === 0 && <p className={styles.none}>No source is called “{typed.trim()}”.</p>}
      <div
        ref={list}
        id={id}
        role="listbox"
        aria-label="Sources"
        tabIndex={-1}
        className={styles.list}
        // The search keeps the focus, and with it the keys.
        onMouseDown={(event) => event.preventDefault()}
      >
        {found.map((one, i) => (
          // biome-ignore lint/a11y/useFocusableInteractive: the search keeps the focus, and says which one the keys are on.
          // biome-ignore lint/a11y/useKeyWithClickEvents: the search hears the keys.
          <div
            key={one.id}
            id={`${id}-${i}`}
            role="option"
            aria-selected={one.id === chosen}
            data-tip={tipOf(one.title, one.isHidden ? FITS_LITTLE : FITS)}
            data-at={i === on || undefined}
            // Not when the lines go by under a pointer that stands still.
            onPointerMove={(event) => i !== on && (event.movementX || event.movementY) && setAt(i)}
            onClick={() => choose(one.id)}
          >
            <span>{one.title}</span>
            {one.isHidden && <small>Hidden in value picker</small>}
            <small>{one.count}</small>
          </div>
        ))}
      </div>
    </>
  );
}

interface Props {
  /** In the order they stand in the list below. */
  sources: readonly Offered[];
  /** Empty: all of them. */
  chosen: string;
  onChoose: (id: string) => void;
}

/** Of which source the values are shown. What was chosen stays in sight, and one press goes back to all. */
export function SourceChooser({ sources, chosen, onChoose }: Props) {
  const [by, setBy] = useState<Element>();
  /** Whether it was open when it was pressed: the press has closed it by then. */
  const was = useRef(false);
  const button = useRef<HTMLButtonElement>(null);
  const all: readonly Offered[] = [
    { id: "", title: ALL, count: sources.reduce((sum, { count }) => sum + count, 0) },
    ...sources,
  ];
  const own = all.find(({ id }) => id === chosen);
  return (
    <div className={styles.chooser}>
      <button
        ref={button}
        type="button"
        className={opener.opener}
        aria-label={`Source: ${own?.title ?? chosen}`}
        data-tip={tipOf(own?.title ?? chosen, FITS_LITTLE)}
        aria-haspopup="listbox"
        aria-expanded={by !== undefined}
        onPointerDown={() => {
          was.current = by !== undefined;
        }}
        onClick={(event) => {
          if (!was.current) setBy(event.currentTarget);
          was.current = false;
        }}
      >
        <Icon name="sources" />
        <span>{own?.title ?? chosen}</span>
        {own && <small>{own.count}</small>}
        <Icon name="down" />
      </button>
      {chosen !== "" && (
        <Button
          kind="bare"
          icon="close"
          tip="Show all sources"
          onClick={() => {
            onChoose("");
            // This one goes, and the keys go on from here.
            button.current?.focus();
          }}
        />
      )}
      {by && (
        <Pop by={by} className={styles.pop} onClose={() => setBy(undefined)}>
          <List sources={all} chosen={chosen} onChoose={onChoose} />
        </Pop>
      )}
    </div>
  );
}
