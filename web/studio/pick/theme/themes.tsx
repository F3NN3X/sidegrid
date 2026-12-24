import { useLayoutEffect, useMemo, useRef } from "react";
import type { Screen, Theme, ThemeChoice, WireValue } from "../../../formats/types.ts";
import type { Part } from "../../draw/around.ts";
import { useRested } from "../../draw/rested.ts";
import { useMistake } from "../../draw/worn.ts";
import { Pictures } from "../../form/pictures.tsx";
import styles from "./themes.module.css";

interface Props {
  themes: ReadonlyMap<string, Part<Theme>>;
  /** What each value is: those of the mock-up are made up. */
  known: readonly WireValue[];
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

/** Windows itself says it, so it is there with no program that reads sensors. */
const MEMORY = (style: string, name: string) => ({ settings: { value: "mem.load", style, name } });
/** What every theme is shown on: a gauge, bars, a graph and a clock, the same for all, so that they can be told apart and are drawn quickly. */
const MOCK_UP: Screen = {
  format: 1,
  title: "Theme",
  size: { width: 640, height: 360 },
  grid: { columns: 2, rows: 5, gap: 10, pad: 10 },
  theme: "",
  pages: [
    {
      id: "one",
      title: "One",
      cards: [
        { id: "clock", widget: "sidegrid/clock", at: [0, 0, 1, 2] },
        { id: "memory", widget: "sidegrid/memory", at: [0, 2, 1, 3] },
        { id: "gauge", widget: "sidegrid/value", at: [1, 0, 1, 3], ...MEMORY("gauge", "Gauge") },
        { id: "graph", widget: "sidegrid/value", at: [1, 3, 1, 2], ...MEMORY("graph", "Graph") },
      ],
    },
  ],
};
/** The sources its widgets read. Values are made up only for these. */
const READS = ["mem", "now"];

/** All themes there are, each on the same mock-up. The one that is chosen is seen on the page itself. */
export function Themes({ themes, known, shown, worn, onTheme }: Props) {
  const read = useMemo(() => known.filter(({ id }) => READS.includes(id.split(".")[0])), [known]);
  const now = useRested(shown);
  // Each stays the same object when another one is chosen, so that only the chosen one is drawn again.
  const plain = useMemo(
    () =>
      [...themes.values()].map(({ name: id, doc }) => ({ id, title: doc?.title, screen: { ...MOCK_UP, theme: id } })),
    [themes],
  );
  const all = useMemo(
    () => plain.map((one) => (one.id === now.use ? { ...one, screen: { ...MOCK_UP, theme: now } } : one)),
    [plain, now],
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
    // Classic is the usual one, so it comes first of Sidegrid's.
    const isUsual = (id: string) => Number(id === "sidegrid/classic");
    options.sort((a, b) => isUsual(b.id) - isUsual(a.id) || a.title.localeCompare(b.title));
    const broken = own.filter((one) => one.title === undefined);
    if (own.length === 0) return null;
    return (
      <section key={title} className={styles.themes}>
        <h2>{title}</h2>
        {options.length > 0 && (
          <Pictures
            isWhole
            label={title}
            name="mine/theme"
            known={read}
            options={options}
            value={shown.use}
            onValue={onTheme}
          />
        )}
        {broken.map(({ id }) => (
          <Broken key={id} name={id} />
        ))}
      </section>
    );
  });
  return <div ref={list}>{groups}</div>;
}
