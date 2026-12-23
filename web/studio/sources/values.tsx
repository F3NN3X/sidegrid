import { type CSSProperties, memo, useEffect, useMemo, useRef, useState } from "react";
import type { WireValueList } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { theLive } from "../live.ts";
import { find, inOrder } from "../pick/value/found.ts";
import { useAnswers } from "../pick/value/now.ts";
import { useWritten } from "../pick/value/written.ts";
import { Search } from "./search.tsx";
import { ago, useTick } from "./tick.ts";
import styles from "./values.module.css";
import { useFollowed, useInView } from "./window.ts";

/** How high a row is, as values.module.css has it. */
const HEIGHT = 34;

const Row = memo(function Row(row: {
  id: string;
  /** The first is 0. */
  at: number;
  label: string;
  value: string;
  age: string;
  source: string;
  isOn: boolean;
  onChoose: (id: string) => void;
}) {
  return (
    <tr aria-rowindex={row.at + 2} aria-current={row.isOn || undefined} style={{ top: row.at * HEIGHT }}>
      <td>
        <button type="button" data-tip={row.id} onClick={() => row.onChoose(row.id)}>
          {row.label}
        </button>
      </td>
      <td className={styles.now}>{row.value}</td>
      <td>{row.age}</td>
      <td>{row.source}</td>
    </tr>
  );
});

interface Props {
  list: WireValueList;
  /** Only those of this source. */
  source?: string;
  chosen?: string;
  onChoose: (id: string) => void;
}

/** Every value there is, as it is now: there can be hundreds, so only what is in view is drawn and followed. */
export function Values({ list, source, chosen, onChoose }: Props) {
  const [typed, setTyped] = useState("");
  const live = theLive();
  const answers = useAnswers();
  const rows = useRef<HTMLTableSectionElement>(null);
  // Hundreds are put in order only when a source comes or goes.
  const all = useMemo(() => {
    const sources = list.sources.map(({ id, title, reader }) => ({ id, title, isAway: answers(reader) === false }));
    return inOrder(sources)
      .filter(({ id }) => !source || id === source)
      .flatMap(({ id, title }) =>
        list.values.filter((value) => value.source === id).map((value) => ({ ...value, from: title })),
      );
  }, [list, answers, source]);
  const shown = useMemo(() => find(all, typed), [all, typed]);
  const [first, last] = useInView(rows, shown.length, HEIGHT);
  const inView = shown.slice(first, last);
  useFollowed(inView.map(({ id }) => id));
  useTick();
  const written = useWritten();
  // What is found is read from its first line, however far down the list was.
  const search = (text: string) => {
    setTyped(text);
    if (rows.current) rows.current.scrollTop = 0;
  };
  // One that was chosen from somewhere else can be far down.
  const at = shown.findIndex(({ id }) => id === chosen);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only another choice moves what is seen.
  useEffect(() => {
    const own = rows.current;
    if (at < 0 || !own) return;
    const [top, bottom] = [at * HEIGHT, (at + 1) * HEIGHT];
    if (top < own.scrollTop) own.scrollTop = top;
    else if (bottom > own.scrollTop + own.clientHeight) own.scrollTop = bottom - own.clientHeight;
  }, [chosen, at < 0]);

  if (all.length === 0)
    return (
      <Empty icon="sources" title="No values yet">
        <p>They come as soon as a source answers. The overview says what helps.</p>
      </Empty>
    );
  return (
    <section className={shown.length > 0 ? `${styles.all} ${styles.full}` : styles.all}>
      <h2>{list.sources.find(({ id }) => id === source)?.title ?? "All values"}</h2>
      <Search label="Search the values" placeholder="Search by name or source" value={typed} onValue={search}>
        {shown.length} {shown.length === 1 ? "value" : "values"}
      </Search>
      {shown.length === 0 ? (
        <Empty icon="search" title="Nothing is called that">
          <Button onClick={() => search("")}>Show all</Button>
        </Empty>
      ) : (
        <table className={styles.values} aria-label="Values" aria-rowcount={shown.length + 1}>
          <thead>
            <tr aria-rowindex={1}>
              <th>Value</th>
              <th>Now</th>
              <th>Read</th>
              <th>Source</th>
            </tr>
          </thead>
          {/* As high inside as all of them, whichever are drawn: nothing in it moves another while it is scrolled. */}
          <tbody ref={rows} style={{ "--high": `${shown.length * HEIGHT}px` } as CSSProperties}>
            {inView.map((value, i) => (
              <Row
                key={value.id}
                id={value.id}
                at={first + i}
                label={value.label}
                value={written(live.get(value.id), value)}
                age={ago(live.get(value.id) === null ? undefined : live.age(value.id))}
                source={value.from}
                isOn={value.id === chosen}
                onChoose={onChoose}
              />
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}
