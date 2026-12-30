import { Fragment, type KeyboardEvent, useContext, useEffect, useId, useRef, useState } from "react";
import { Text } from "../../../ui/field.tsx";
import { Pop } from "../../../ui/pop.tsx";
import { useFormAround } from "../../form/around.tsx";
import { inWords } from "../../form/words.ts";
import { type Offered, SURE, useOffered } from "./commands.ts";
import { ByItself, isFit } from "./itself.ts";
import styles from "./list.module.css";
import { ARRANGE_MONITORS, BACK, RUN, SET_WALLPAPER, STOP } from "./steps.ts";

const COUNT = new Intl.ListFormat("en", { type: "conjunction" });

function aboutOf({ about: { command }, lack }: Offered): string {
  const needs = Object.keys(command.with ?? {}).map((key) => inWords(key).toLowerCase());
  const all = [
    lack,
    command.confirm && SURE[command.confirm],
    needs.length > 0 && `Asks for ${COUNT.format(needs)}`,
    command.about?.replace(/\.$/, ""),
  ];
  return all.filter(Boolean).join(". ");
}

function find(all: readonly Offered[], asked: string): readonly Offered[] {
  const words = asked.toLowerCase().split(/\s+/);
  return all.filter(({ about, of }) => {
    const text = `${about.command.title} ${of} ${about.name}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

/** Where the first is that begins with what is typed, or has it in its name. */
function bestOf(found: readonly Offered[], asked: string): number {
  const typed = asked.trim().toLowerCase();
  const has = (is: "startsWith" | "includes") =>
    found.findIndex(({ about }) => about.command.title.toLowerCase()[is](typed));
  return Math.max(0, has("startsWith") < 0 ? has("includes") : has("startsWith"));
}

interface Props {
  by: Element;
  chosen?: string;
  onChoose: (command: Offered & { name: string }) => void;
  onClose: () => void;
}

/** All that can be done, by what it is for. The keys go through it while the search has the focus. Nothing is done here. */
export function CommandList({ by, chosen, onChoose, onClose }: Props) {
  const { isScene } = useFormAround();
  const isItself = useContext(ByItself);
  const offered = useOffered();
  // A scene runs and stops no other one, and does what no button can.
  const not = isScene ? [RUN, STOP, BACK] : [SET_WALLPAPER, ARRANGE_MONITORS];
  const all = offered.filter(
    ({ name }) => (name === undefined && !isItself) || (name && !not.includes(name) && (!isItself || isFit(name))),
  );
  const [asked, ask] = useState("");
  const found = find(all, asked);
  const [at, setAt] = useState(() =>
    Math.max(
      0,
      all.findIndex(({ name }) => name !== undefined && name === chosen),
    ),
  );
  const list = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const id = useId();
  const on = Math.min(at, found.length - 1);
  const see = (n: number) => list.current?.querySelector(`[data-n="${n}"]`)?.scrollIntoView({ block: "nearest" });
  // Not before it is open: what can't be seen takes no focus. The one that is chosen can be far down.
  // biome-ignore lint/correctness/useExhaustiveDependencies: once.
  useEffect(() => {
    search.current?.focus();
    see(at);
  }, []);
  const choose = ({ name, ...rest }: Offered) => {
    if (name === undefined) return;
    // First the focus goes back to where it was.
    list.current?.closest<HTMLElement>("[popover]")?.hidePopover();
    onChoose({ name, ...rest });
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const to = { ArrowDown: on + 1, ArrowUp: on - 1, PageDown: on + 6, PageUp: on - 6 }[event.key];
    if (to !== undefined) {
      const next = Math.max(0, Math.min(found.length - 1, to));
      setAt(next);
      see(next);
    } else if (event.key === "Enter" && found[on]) choose(found[on]);
    else return;
    event.preventDefault();
  };
  return (
    <Pop by={by} className={styles.pop} onClose={onClose}>
      <Text
        ref={search}
        id={undefined}
        type="search"
        role="combobox"
        aria-label="Search actions"
        aria-expanded="true"
        aria-controls={id}
        aria-activedescendant={found[on] && `${id}-${on}`}
        placeholder="Search"
        value={asked}
        onChange={({ target }) => {
          ask(target.value);
          // They stay with what they are for, so the best one can be further down.
          const best = bestOf(find(all, target.value), target.value);
          setAt(best);
          requestAnimationFrame(() => see(best));
        }}
        onKeyDown={onKeyDown}
      />
      <div
        ref={list}
        id={id}
        role="listbox"
        aria-label="Actions"
        tabIndex={-1}
        className={styles.list}
        // The search keeps the focus, and with it the keys.
        onMouseDown={(event) => event.preventDefault()}
      >
        {found.map((one, n) => (
          <Fragment key={`${one.of} ${one.name ?? one.about.name}`}>
            {found[n - 1]?.of !== one.of && (
              <h3 role="presentation" className={styles.of}>
                {one.of}
              </h3>
            )}
            {/* biome-ignore lint/a11y/useFocusableInteractive: the search keeps the focus, and says which one the keys are on. */}
            {/* biome-ignore lint/a11y/useKeyWithClickEvents: the search hears the keys. */}
            <div
              id={`${id}-${n}`}
              role="option"
              aria-label={`${one.about.command.title}, ${one.of}`}
              aria-selected={one.name !== undefined && one.name === chosen}
              aria-disabled={one.name === undefined || undefined}
              data-n={n}
              data-at={n === on || undefined}
              onPointerMove={(event) => n !== on && (event.movementX || event.movementY) && setAt(n)}
              onClick={() => choose(one)}
            >
              <span>{one.about.command.title}</span>
              <small>{aboutOf(one)}</small>
            </div>
          </Fragment>
        ))}
      </div>
      {found.length === 0 && <p className={styles.none}>No matching actions.</p>}
    </Pop>
  );
}
