import {
  type CSSProperties,
  memo,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { WireValueList } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { type Chip, Chips } from "../../ui/chips.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Empty } from "../../ui/note.tsx";
import { theLive } from "../live.ts";
import { isOtherPc, isOwn } from "../pick/sensors/own.ts";
import { find, inOrder } from "../pick/value/found.ts";
import { useAnswers } from "../pick/value/now.ts";
import { useWritten } from "../pick/value/written.ts";
import { valuesIn } from "./cards.ts";
import { devicesOf } from "./devices.ts";
import { groupsOf, type Line, type Listed, linesOf } from "./lines.ts";
import { Search } from "./search.tsx";
import { ago, useTick } from "./tick.ts";
import { isDrawn, useTraces } from "./traces.ts";
import styles from "./values.module.css";
import { useFollowed, useInView } from "./window.ts";

/** How high a line is, as values.module.css has it. */
const HEIGHT = 34;
/** The source with the sensors as they came: their labels begin with the device. */
const SENSORS = "sensors";
const EVERY = "";
const NONE: ReadonlySet<string> = new Set();

const Row = memo(function Row(row: {
  id: string;
  /** The first is 0. */
  at: number;
  label: string;
  /** The device, which stands over it. */
  device?: string;
  value: string;
  age: string;
  hasTrace: boolean;
  depth: number;
  isOn: boolean;
  onChoose: (id: string) => void;
}) {
  const { label, device } = row;
  const short = device && label.startsWith(`${device} `) ? label.slice(device.length + 1) : label;
  return (
    <tr
      aria-rowindex={row.at + 2}
      aria-current={row.isOn || undefined}
      data-depth={row.depth}
      style={{ top: row.at * HEIGHT }}
    >
      <td>
        <button
          type="button"
          aria-label={short === label ? undefined : label}
          data-tip={row.id}
          onClick={() => row.onChoose(row.id)}
        >
          {short}
        </button>
      </td>
      <td className={styles.now}>{row.value}</td>
      {/* What is in it is drawn by traces.ts once the list rests, and never by React. */}
      <td data-trace={row.hasTrace ? row.id : undefined} />
      <td>{row.age}</td>
    </tr>
  );
});

const Group = memo(function Group(group: {
  id: string;
  at: number;
  title: string;
  count: number;
  depth: number;
  isFolded: boolean;
  onFold: (id: string) => void;
}) {
  return (
    <tr
      className={styles.group}
      data-depth={group.depth}
      aria-rowindex={group.at + 2}
      style={{ top: group.at * HEIGHT }}
    >
      <th scope="rowgroup" colSpan={4}>
        <button type="button" aria-expanded={!group.isFolded} onClick={() => group.onFold(group.id)}>
          <Icon name="down" />
          <span>{group.title}</span>
          <small> {group.count}</small>
        </button>
      </th>
    </tr>
  );
});

/** What was folded, for as long as the studio is open. */
let remembered = NONE;

/** Which groups are folded. While something is searched all that is found is seen, and what is folded then counts only for that. */
function useFolds(typed: string) {
  const [usual, setUsual] = useState(remembered);
  const [found, setFound] = useState({ typed, folded: NONE });
  const isSearch = typed.trim() !== "";
  const folded = isSearch ? (found.typed === typed ? found.folded : NONE) : usual;
  const change = useCallback(
    (to: (now: ReadonlySet<string>) => ReadonlySet<string>) => {
      if (isSearch) return setFound((now) => ({ typed, folded: to(now.typed === typed ? now.folded : NONE) }));
      remembered = to(remembered);
      setUsual(remembered);
    },
    [isSearch, typed],
  );
  return { folded, change };
}

interface ListProps {
  /** What scrolls. */
  rows: RefObject<HTMLTableSectionElement | null>;
  lines: readonly Line[];
  chosen?: string;
  onChoose: (id: string) => void;
  onFold: (id: string) => void;
  /** Another number each time a history was cleared: the lines begin again. */
  cleared: number;
}

/** By itself, so that scrolling draws nothing else again. */
const List = memo(function List({ rows, lines, chosen, onChoose, onFold, cleared }: ListProps) {
  const live = theLive();
  const [first, last] = useInView(rows, lines.length, HEIGHT);
  const inView = lines.slice(first, last);
  useFollowed(inView.flatMap((one) => (one.is === "value" ? [one.id] : [])));
  useTraces(rows, lines, HEIGHT, cleared);
  useTick();
  const written = useWritten();
  return (
    <table className={styles.values} aria-label="Values" aria-rowcount={lines.length + 1}>
      <thead>
        <tr aria-rowindex={1}>
          <th>Value</th>
          <th>Now</th>
          <th>Last minute</th>
          <th>Read</th>
        </tr>
      </thead>
      {/* As high inside as all of them, whichever are drawn: nothing in it moves another while it is scrolled. */}
      <tbody ref={rows} style={{ "--high": `${lines.length * HEIGHT}px` } as CSSProperties}>
        {inView.map((line, i) => {
          if (line.is === "group") {
            const { is: _, ...group } = line;
            return <Group key={`group ${line.id}`} {...group} at={first + i} onFold={onFold} />;
          }
          const { value, depth } = line;
          return (
            <Row
              key={value.id}
              id={value.id}
              at={first + i}
              label={value.label}
              device={value.device}
              value={written(live.get(value.id), value)}
              age={ago(live.get(value.id) === null ? undefined : live.age(value.id))}
              hasTrace={isDrawn(value)}
              depth={depth}
              isOn={value.id === chosen}
              onChoose={onChoose}
            />
          );
        })}
      </tbody>
    </table>
  );
});

interface Props {
  list: WireValueList;
  /** Only those of this source. */
  source?: string;
  /** Undefined: of all of them. */
  onSource: (source: string | undefined) => void;
  /** Opens what the user calls the source, and whether it is offered. */
  onAbout: () => void;
  chosen?: string;
  onChoose: (id: string) => void;
  cleared: number;
}

/** Every value there is, as it is now: there can be hundreds, so only what is in view is drawn and followed. */
export function Values({ list, source, onSource, onAbout, chosen, onChoose, cleared }: Props) {
  const [typed, setTyped] = useState("");
  const { folded, change } = useFolds(typed);
  const answers = useAnswers();
  const rows = useRef<HTMLTableSectionElement>(null);
  // Hundreds are put in order only when a source comes or goes.
  const every = useMemo(() => {
    const sources = list.sources.map((one) => ({ ...one, isAway: answers(one.reader) === false }));
    const isSensor = (of: string) => of === SENSORS || isOwn(of) || isOtherPc(of);
    const own = list.values.filter((value) => isSensor(value.source));
    const devices = devicesOf(own.map(({ label, given }) => given ?? label));
    return inOrder(sources).map(({ id, title, hidden }) => ({
      ...{ id, title, hidden },
      values: list.values.flatMap((value): Listed[] => {
        if (value.source !== id) return [];
        return [{ ...value, from: title, device: devices.get(value.given ?? value.label) }];
      }),
    }));
  }, [list, answers]);
  const all = useMemo(
    () => every.flatMap(({ id, values }) => (source === undefined || id === source ? values : [])),
    [every, source],
  );
  const found = useMemo(() => find(all, typed), [all, typed]);
  const lines = useMemo(() => linesOf(found, source !== undefined, folded), [found, source, folded]);
  // What is found is read from its first line, however far down the list was. So is another source.
  const toTop = () => {
    if (rows.current) rows.current.scrollTop = 0;
  };
  const search = (text: string) => {
    setTyped(text);
    toTop();
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: for each source.
  useLayoutEffect(toTop, [source]);
  const fold = useCallback(
    (id: string) =>
      change((now) => (now.has(id) ? new Set([...now].filter((one) => one !== id)) : new Set([...now, id]))),
    [change],
  );
  const groups = useMemo(() => new Set(all.flatMap(groupsOf)), [all]);
  // One that was chosen from somewhere else can be in a group that is folded, and far down. It is looked for once: whatever is folded or
  // searched after that, the list stays where the user has it.
  const unfolded = useRef<string>(undefined);
  const sought = useRef<string>(undefined);
  useEffect(() => {
    const own = all.find(({ id }) => id === chosen);
    if (unfolded.current === chosen || (chosen !== undefined && !own)) return;
    unfolded.current = chosen;
    const its = own ? groupsOf(own) : [];
    change((now) => (its.some((id) => now.has(id)) ? new Set([...now].filter((id) => !its.includes(id))) : now));
  }, [chosen, all, change]);
  useEffect(() => {
    if (chosen === undefined) sought.current = undefined;
    const own = rows.current;
    if (sought.current === chosen || !own) return;
    const at = lines.findIndex((one) => one.is === "value" && one.id === chosen);
    if (at < 0) return;
    sought.current = chosen;
    const [top, bottom] = [at * HEIGHT, (at + 1) * HEIGHT];
    if (top < own.scrollTop) own.scrollTop = top;
    else if (bottom > own.scrollTop + own.clientHeight) own.scrollTop = bottom - own.clientHeight;
  }, [chosen, lines]);

  const chips: Chip<string>[] = every.flatMap(({ id, title, hidden, values }) => {
    if (values.length === 0) return [];
    const tip = hidden ? "Hidden in value picker" : undefined;
    return [{ value: id, title, count: hidden ? "Hidden" : values.length, tip }];
  });
  if (chips.length === 0)
    return (
      <Empty icon="sources" title="No values yet">
        <p>Values appear when a source connects. Check Sources for connection issues.</p>
      </Empty>
    );
  const hasGroups = lines.some(({ is }) => is === "group");
  return (
    <section className={lines.length > 0 ? `${styles.all} ${styles.full}` : styles.all}>
      <header className={styles.head}>
        <h2>{list.sources.find(({ id }) => id === source)?.title ?? "All values"}</h2>
        {source !== undefined && (
          <Button kind="bare" onClick={onAbout}>
            Rename or hide
          </Button>
        )}
      </header>
      <div className={styles.chips}>
        <Chips
          label="Values of"
          isLine
          value={source ?? EVERY}
          onValue={(id) => onSource(id === EVERY ? undefined : id)}
          options={[{ value: EVERY, title: "All", count: list.values.length }, ...chips]}
        />
      </div>
      <div className={styles.tools}>
        <Search label="Search values" placeholder="Search by name or source" value={typed} onValue={search}>
          {valuesIn(found.length)}
        </Search>
        {hasGroups && (
          <div>
            <Button kind="bare" onClick={() => change(() => NONE)}>
              Expand all
            </Button>
            <Button
              kind="bare"
              onClick={() => {
                change((now) => new Set([...now, ...groups]));
                toTop();
              }}
            >
              Collapse all
            </Button>
          </div>
        )}
      </div>
      {lines.length === 0 ? (
        <Empty icon="search" title="No matches">
          <Button onClick={() => search("")}>Show all</Button>
        </Empty>
      ) : (
        <List cleared={cleared} rows={rows} lines={lines} chosen={chosen} onChoose={onChoose} onFold={fold} />
      )}
    </section>
  );
}
