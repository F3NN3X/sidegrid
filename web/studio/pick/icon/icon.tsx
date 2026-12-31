import icons from "virtual:icons";
import { createElement, type KeyboardEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import type { AnyIcon } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Text } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Pop } from "../../../ui/pop.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { MINE } from "../../files/names.ts";
import { Draft } from "../../form/draft.tsx";
import { inWords } from "../../form/words.ts";
import { Opener } from "../opener.tsx";
import { Programs } from "../picture/programs.tsx";
import styles from "./icon.module.css";
import { findIcons } from "./names.ts";
import { OwnIcon, useOwnIcons } from "./own.tsx";

const NAMES = Object.keys(icons).sort();
const MOST_LETTERS = 3;
/** Stands for them where an icon has a name. */
const LETTERS = "letters:";
/** How many are beside each other, how high a line of them is in px, and how many lines are drawn over and under those that are seen. */
const [WIDE, HIGH, MORE] = [8, 42, 2];

/** One of those that come with Sidegrid. */
function Drawn({ name }: { name: string }) {
  return (
    <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
      {icons[name].map(([tag, attributes]) => createElement(tag, { ...attributes, key: JSON.stringify(attributes) }))}
    </svg>
  );
}

function Sign({ name }: { name: string }) {
  if (Object.hasOwn(icons, name)) return <Drawn name={name} />;
  return name.startsWith(MINE) ? <OwnIcon name={name.slice(MINE.length)} /> : <Icon name="image" />;
}

/** An icon as a small picture of it, whatever kind it is. */
export const IconSign = ({ icon }: { icon: AnyIcon }) =>
  typeof icon === "string" ? <Sign name={icon} /> : <span className={styles.sign}>{icon.letters}</span>;

function titleOf(name: string): string {
  if (Object.hasOwn(icons, name)) return inWords(name);
  const value = /^\{(.+)\}$/.exec(name)?.[1];
  return value ? `Follows ${value}` : name.slice(name.lastIndexOf("/") + 1);
}

interface GridProps {
  label: string;
  names: readonly string[];
  chosen: string;
  onChoose: (name: string) => void;
  /** What is said when there is none. */
  children: ReactNode;
}

/** Icons beside each other, with a search over them that has the focus. Only those in view are drawn. */
function Grid(props: GridProps & { asked: string; onAsk: (asked: string) => void }) {
  const { label, names, chosen, asked, onAsk, onChoose, children } = props;
  const [at, setAt] = useState(() => Math.max(0, names.indexOf(chosen)));
  /** The keys are among the icons, and not in what is typed. */
  const [isIn, setIn] = useState(false);
  const [seen, setSeen] = useState({ from: 0, to: 8 });
  const box = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const id = useId();
  const look = () => {
    const { scrollTop, clientHeight } = box.current as HTMLDivElement;
    const from = Math.max(0, Math.floor(scrollTop / HIGH) - MORE);
    const to = Math.ceil((scrollTop + clientHeight) / HIGH) + MORE;
    setSeen((before) => (before.from === from && before.to === to ? before : { from, to }));
  };
  const show = (n: number) => {
    const own = box.current as HTMLDivElement;
    const top = Math.floor(n / WIDE) * HIGH;
    if (top < own.scrollTop) own.scrollTop = top;
    else if (top + HIGH > own.scrollTop + own.clientHeight) own.scrollTop = top + HIGH - own.clientHeight;
    look();
  };
  // Not before it is open: what can't be seen takes no focus and has no height. The one that is chosen can be far down.
  // biome-ignore lint/correctness/useExhaustiveDependencies: once.
  useEffect(() => {
    search.current?.focus();
    show(at);
  }, []);
  const on = Math.min(at, names.length - 1);
  const onKeyDown = (event: KeyboardEvent) => {
    const isAcross = isIn || !asked;
    const across = isAcross ? { ArrowLeft: -1, ArrowRight: 1, Home: -on, End: names.length }[event.key] : undefined;
    const by = across ?? { ArrowDown: WIDE, ArrowUp: -WIDE, PageDown: WIDE * 5, PageUp: WIDE * -5 }[event.key];
    if (by !== undefined && names.length > 0) {
      const to = Math.max(0, Math.min(names.length - 1, on + by));
      setAt(to);
      setIn(true);
      show(to);
    } else if (event.key === "Enter" && names[on]) onChoose(names[on]);
    else return;
    event.preventDefault();
  };
  return (
    <>
      <Text
        ref={search}
        type="search"
        role="combobox"
        aria-label="Search the icons"
        aria-expanded="true"
        aria-controls={id}
        aria-activedescendant={names[on] && `${id}-${on}`}
        placeholder="Search"
        value={asked}
        onChange={({ target }) => {
          onAsk(target.value);
          setAt(0);
          setIn(false);
          (box.current as HTMLDivElement).scrollTop = 0;
        }}
        onKeyDown={onKeyDown}
      />
      <div
        ref={box}
        id={id}
        role="listbox"
        aria-label={label}
        tabIndex={-1}
        className={styles.grid}
        onScroll={look}
        // The search keeps the focus, and with it the keys.
        onMouseDown={(event) => event.preventDefault()}
      >
        {names.length === 0 && <p className={styles.none}>{children}</p>}
        <div role="presentation" style={{ height: Math.ceil(names.length / WIDE) * HIGH }}>
          {names.slice(seen.from * WIDE, seen.to * WIDE).map((name, i) => {
            const n = seen.from * WIDE + i;
            return (
              // biome-ignore lint/a11y/useFocusableInteractive: the search keeps the focus, and says which one the keys are on.
              // biome-ignore lint/a11y/useKeyWithClickEvents: the search hears the keys.
              <div
                key={name}
                id={`${id}-${n}`}
                role="option"
                aria-label={titleOf(name)}
                aria-selected={name === chosen}
                aria-setsize={names.length}
                aria-posinset={n + 1}
                data-at={n === on || undefined}
                style={{ top: Math.floor(n / WIDE) * HIGH, left: `${((n % WIDE) * 100) / WIDE}%` }}
                // Not when they go by under a pointer that stands still.
                onPointerMove={(event) => n !== on && (event.movementX || event.movementY) && setAt(n)}
                onClick={() => onChoose(name)}
              >
                <Sign name={name} />
              </div>
            );
          })}
        </div>
      </div>
      <p className={styles.name}>{names[on] ? titleOf(names[on]) : "\u00a0"}</p>
    </>
  );
}

type From = "set" | "own" | "programs";

interface ListProps {
  by: Element;
  chosen: string;
  none?: string;
  /** What the letters would be. Undefined: it can only be one that comes with Sidegrid. */
  letters: string | undefined;
  onChoose: (icon: AnyIcon | "") => void;
  onClose: () => void;
}

function IconList({ by, chosen, none, letters, onChoose, onClose }: ListProps) {
  const [from, setFrom] = useState<From>(chosen.startsWith(MINE) ? "own" : "set");
  const [asked, ask] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const { files, why } = useOwnIcons(from === "own");
  const words = asked.toLowerCase().split(/\s+/);
  const own = (files ?? [])
    .map(({ name }) => name)
    .filter((name) => words.every((w) => name.toLowerCase().includes(w)));
  const names = from === "set" ? findIcons(NAMES, asked) : own.map((name) => `${MINE}${name}`);
  const choose = (icon: AnyIcon | "") => {
    // First the focus goes back to where it was.
    box.current?.closest<HTMLElement>("[popover]")?.hidePopover();
    onChoose(icon);
  };
  const isEmpty = from === "own" && !asked;
  return (
    <Pop by={by} className={styles.pop} onClose={onClose}>
      <div ref={box} className={styles.box}>
        <div className={styles.head}>
          {letters !== undefined && (
            <Segments
              label="Source"
              options={[
                { value: "set", title: "Icons" },
                { value: "own", title: "Yours" },
                { value: "programs", title: "Programs" },
              ]}
              value={from}
              onValue={setFrom}
            />
          )}
          {none && (
            <Button aria-pressed={chosen === ""} onClick={() => choose("")}>
              {none}
            </Button>
          )}
          {letters !== undefined && (
            <Button aria-pressed={chosen === LETTERS} onClick={() => choose({ letters })}>
              Letters
            </Button>
          )}
        </div>
        {from === "programs" ? (
          <Programs onChoose={(name) => choose(name as AnyIcon)} />
        ) : (
          <Grid
            // What the keys are on is of one of the two. The files come a moment later.
            key={`${from} ${files !== undefined}`}
            label={from === "set" ? "Icons" : "Yours"}
            {...{ names, chosen, asked }}
            onAsk={ask}
            onChoose={(name) => choose(name as AnyIcon)}
          >
            {why ??
              (from === "own" && !files
                ? "Loading…"
                : isEmpty
                  ? "Add icons or pictures to your library first."
                  : "No matching icons.")}
          </Grid>
        )}
      </div>
    </Pop>
  );
}

interface Props {
  /** Empty: none. */
  value: AnyIcon | "";
  /** What it is called when there is none. Left out: there has to be one. */
  none?: string;
  /** What the first letters are taken from. Left out: it can't have letters, nor a picture of the user's. */
  letters?: string;
  onValue: (value: AnyIcon | "", isTyped?: boolean) => void;
}

/** An icon: one that comes with Sidegrid, a picture of the user's, a few letters, or none. */
export function IconChoice({ value, none, letters, onValue }: Props) {
  const own = typeof value === "string" ? value : "";
  const isLetters = typeof value === "object";
  const first = [...(letters ?? "").replace(/\s/g, "")].slice(0, 2).join("").toUpperCase() || "A";
  return (
    <div className={styles.choice}>
      <Opener
        sign={own && <Sign name={own} />}
        opens={(by, close) => (
          <IconList
            {...{ by, none }}
            chosen={isLetters ? LETTERS : own}
            letters={letters === undefined ? undefined : first}
            // Those that are there already stay.
            onChoose={(icon) => (isLetters && typeof icon === "object" ? undefined : onValue(icon))}
            onClose={close}
          />
        )}
      >
        {isLetters ? "Letters" : own ? titleOf(own) : none}
      </Opener>
      {isLetters && (
        <span className={styles.letters}>
          <Draft
            id={undefined}
            aria-label="Letters"
            maxLength={MOST_LETTERS}
            value={value.letters}
            wrong={(typed) => (typed.trim() ? undefined : "At least one.")}
            onValue={(typed) => onValue({ letters: typed }, true)}
          />
        </span>
      )}
    </div>
  );
}
