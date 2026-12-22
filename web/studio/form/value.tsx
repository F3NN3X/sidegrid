import { type KeyboardEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import type { ValueSetting, WireValue } from "../../formats/types.ts";
import { Text, useField } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Pop } from "../../ui/pop.tsx";
import { useFormAround, useNameOf } from "./around.tsx";
import styles from "./value.module.css";

type Only = ValueSetting["only"];
/** Drawn at once. More than anybody reads: whoever looks for one types a part of its name. */
const SHOWN = 80;
/** Only offered where a setting asks for them: nothing else can show one. */
const RARE = ["list", "series", "meter", "id"];

/** Those that have each word somewhere, and first those that begin with what is typed. */
function find(known: readonly WireValue[], typed: string, only: Only): WireValue[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  const fits = (type: string) => (only ? (only as string[]).includes(type) : !RARE.includes(type));
  const has = ({ label, id }: WireValue) => {
    const text = `${label} ${id}`.toLowerCase();
    return words.every((word) => text.includes(word));
  };
  const found = known.filter((one) => fits(one.type) && has(one));
  const begins = ({ label, id }: WireValue) => words[0] && `${label} ${id}`.toLowerCase().startsWith(words[0]);
  return words.length > 0 ? [...found.filter(begins), ...found.filter((one) => !begins(one))] : found;
}

interface ListProps {
  by: Element;
  chosen: string;
  only?: Only;
  /** What none is called. Left out: one has to be chosen. */
  none?: string;
  onChoose: (value: string) => void;
  onClose: () => void;
}

/** Every value there is, with a search. The keys go through the list while the search has the focus. */
function ValueList({ by, chosen, only, none, onChoose, onClose }: ListProps) {
  const { known } = useFormAround();
  const [typed, setTyped] = useState("");
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const id = useId();
  // Not before it is open: what can't be seen takes no focus.
  useEffect(() => search.current?.focus(), []);
  const found = useMemo(() => {
    const all = find(known, typed, only);
    // Where somebody is now comes first, as long as nothing is looked for.
    const now = typed ? undefined : all.find((one) => one.id === chosen);
    return now ? [now, ...all.filter((one) => one !== now)] : all;
  }, [known, typed, only, chosen]);
  const options = [
    ...(none !== undefined && !typed ? [{ id: "", label: none }] : []),
    ...found.slice(0, SHOWN).map((one) => ({ id: one.id, label: one.label })),
  ];
  const choose = (value: string) => {
    // First the focus goes back to where it was.
    list.current?.closest<HTMLElement>("[popover]")?.hidePopover();
    onChoose(value);
  };
  const go = (to: number) => {
    setAt(to);
    list.current?.children[to]?.scrollIntoView({ block: "nearest" });
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, PageDown: at + 8, PageUp: at - 8 }[event.key];
    if (to !== undefined) go(Math.max(0, Math.min(options.length - 1, to)));
    else if (event.key === "Enter" && options[at]) choose(options[at].id);
    else return;
    event.preventDefault();
  };
  return (
    <Pop by={by} className={styles.pop} onClose={onClose}>
      <Text
        ref={search}
        role="combobox"
        aria-label="Search the values"
        aria-expanded="true"
        aria-controls={id}
        aria-activedescendant={options[at] && `${id}-${at}`}
        placeholder="Search"
        value={typed}
        onChange={({ target }) => {
          setTyped(target.value);
          setAt(0);
        }}
        onKeyDown={onKeyDown}
      />
      <div ref={list} id={id} role="listbox" aria-label="Values" className={styles.list}>
        {options.map((option, i) => (
          // biome-ignore lint/a11y/useFocusableInteractive: the search keeps the focus, and says which one the keys are on.
          // biome-ignore lint/a11y/useKeyWithClickEvents: the search hears the keys.
          <div
            key={option.id}
            id={`${id}-${i}`}
            role="option"
            aria-selected={option.id === chosen}
            data-at={i === at || undefined}
            onPointerMove={() => i !== at && setAt(i)}
            onClick={() => choose(option.id)}
          >
            <span>{option.label}</span>
            <small>{option.id}</small>
          </div>
        ))}
      </div>
      {found.length > SHOWN && <p className={styles.more}>{found.length - SHOWN} more. Type a part of the name.</p>}
      {options.length === 0 && <p className={styles.more}>No value has this in its name.</p>}
    </Pop>
  );
}

interface Props extends Omit<ListProps, "by" | "onClose"> {
  /** What is on the button. Left out: the value that is chosen. */
  label?: string;
}

/** A button with the value that is chosen, which opens the list of all of them. */
export function ValueButton({ label, ...list }: Props) {
  const [by, setBy] = useState<Element>();
  const nameOf = useNameOf();
  const { id, ...described } = useField();
  const { chosen } = list;
  return (
    <>
      <button
        {...described}
        type="button"
        id={label ? undefined : id}
        className={label ? styles.add : styles.button}
        aria-haspopup="listbox"
        aria-expanded={by !== undefined}
        data-tip={label ? undefined : chosen || undefined}
        onClick={(event) => setBy(event.currentTarget)}
      >
        {label && <Icon name="plus" />}
        <span>{label ?? (chosen ? nameOf(chosen) : (list.none ?? "Choose a value"))}</span>
        {!label && <Icon name="down" />}
      </button>
      {by && <ValueList {...list} by={by} onClose={() => setBy(undefined)} />}
    </>
  );
}
