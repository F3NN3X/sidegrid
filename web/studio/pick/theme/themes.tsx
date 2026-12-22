import { useLayoutEffect, useMemo, useRef } from "react";
import type { Page, Screen, Theme, ThemeChoice } from "../../../formats/types.ts";
import type { Part } from "../../draw/around.ts";
import { useRested } from "../../draw/rested.ts";
import { useMistake } from "../../draw/worn.ts";
import { Pictures } from "../../form/pictures.tsx";
import styles from "./themes.module.css";

interface Props {
  themes: ReadonlyMap<string, Part<Theme>>;
  /** The screen's name, such as `mine/desk`, and what is drawn of it. */
  name: string;
  screen: Screen;
  page: Page;
  /** The theme that is seen now, with what was chosen for it. */
  shown: Exclude<ThemeChoice, string>;
  /** The one that is on. It is another one while one is only tried. */
  worn: string;
  onTheme: (name: string) => void;
}

const GROUPS = [
  { title: "Yours", has: (name: string) => name.startsWith("mine/") },
  { title: "From packages", has: (name: string) => /^[^/]+\./.test(name) },
  { title: "Of Sidegrid", has: (name: string) => name.startsWith("sidegrid/") },
];

function Broken({ name }: { name: string }) {
  const mistake = useMistake(name);
  const more = mistake ? `Its file has a mistake: ${mistake}.` : "Another program has its file.";
  return <p>{`${name.slice(name.indexOf("/") + 1)} can't be used now. ${more}`}</p>;
}

/** All themes there are, each drawn on this page. */
export function Themes({ themes, name, screen, page, shown, worn, onTheme }: Props) {
  // The page alone, in the px it has on its display.
  const base = useRested(
    useMemo((): Screen => {
      const { title, size, grid, pinned, cards, font, background } = screen;
      const { theme: _, ...rest } = page;
      const more = { ...(pinned && { pinned }), ...(cards && { cards }), ...(font && { font }) };
      const own = { ...more, ...(background && { background }) };
      return { format: 1, title, size, grid, theme: "", ...own, pages: [rest] };
    }, [screen, page]),
  );
  const now = useRested(shown);
  const all = useMemo(
    () =>
      [...themes.values()].map(({ name: use, doc }) => ({
        id: use,
        title: doc?.title,
        screen: { ...base, theme: use === now.use ? now : use },
      })),
    [themes, base, now],
  );
  const list = useRef<HTMLDivElement>(null);
  // The one that is on can be far down.
  useLayoutEffect(() => {
    // Newer browsers give a promise here, which React would take for what ends the effect.
    list.current?.querySelector('[aria-checked="true"]')?.scrollIntoView({ block: "nearest" });
  }, []);
  const groups = GROUPS.map(({ title, has }) => {
    const own = all.filter(({ id }) => has(id));
    const options = own.flatMap((one) =>
      one.title === undefined ? [] : [{ ...one, title: one.id === worn ? `${one.title}, on now` : one.title }],
    );
    options.sort((a, b) => a.title.localeCompare(b.title));
    const broken = own.filter((one) => one.title === undefined);
    if (own.length === 0) return null;
    return (
      <section key={title} className={styles.themes}>
        <h2>{title}</h2>
        {options.length > 0 && (
          <Pictures isWhole label={title} name={name} options={options} value={shown.use} onValue={onTheme} />
        )}
        {broken.map(({ id }) => (
          <Broken key={id} name={id} />
        ))}
      </section>
    );
  });
  return <div ref={list}>{groups}</div>;
}
