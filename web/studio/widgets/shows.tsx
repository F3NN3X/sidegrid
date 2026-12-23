import { useMemo, useState } from "react";
import type { WireValue } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Group } from "../../ui/details.tsx";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import { isEditor } from "../editor.ts";
import { go } from "../frame/address.ts";
import { type Reads, useAnswers, useNow, useReads } from "../pick/value/now.ts";
import type { Shown } from "../pick/widget/kinds.ts";
import { readsOf } from "../pick/widget/reads.ts";
import { useLacks } from "../pick/widget/shelf.tsx";
import styles from "./widgets.module.css";

/** So many are there at first: each that is there is followed. */
const MANY = 8;

interface ValueProps {
  value: WireValue;
  from: string;
  /** Nobody gives it now. */
  isAway: boolean;
  /** Where to go for it has been said already. */
  isSaid: boolean;
  reads: Reads;
}

function Value({ value, from, isAway, isSaid, reads }: ValueProps) {
  const now = useNow(value.id, reads);
  return (
    <li>
      <span>
        <b data-tip={value.id}>{value.label}</b>
        <small>{from}</small>
      </span>
      {isAway && !isSaid ? (
        <Button aria-label={`Nobody gives ${value.label}: see the data sources`} onClick={() => go("sources")}>
          Not given
        </Button>
      ) : (
        <span className={now && !isAway ? styles.now : styles.none}>
          {isAway ? "Not given" : now === "" ? "Nothing now" : now}
        </span>
      )}
    </li>
  );
}

/** What a widget reads as it comes: what each is now, and where to go when nobody gives it. */
export function Shows({ widget, around }: { widget: Shown; around: Around }) {
  const all = useMemo(() => readsOf(around, widget.name), [around, widget.name]);
  const [hasAll, setAll] = useState(false);
  const reads = useReads();
  const answers = useAnswers();
  // What helps is done on the PC that runs Sidegrid.
  const found = useLacks(around)(widget);
  const lacks = isEditor ? undefined : found;
  const isPlugin = widget.from?.startsWith("pkg.");
  const shown = hasAll ? all : all.slice(0, MANY);
  return (
    <Group title="What it reads">
      {lacks && (
        <Note>
          <p>
            {isPlugin
              ? `It shows what a connection gives. ${lacks}.`
              : "Nobody gives what it shows now. The data sources say what helps."}
          </p>
          <Button onClick={() => (isPlugin ? go("sources", "connections") : go("sources"))}>
            {isPlugin ? "Go to the connections" : "Go to Data sources"}
          </Button>
        </Note>
      )}
      {all.length === 0 && !lacks && <p className={styles.none}>No values: it shows what you set on its card.</p>}
      {all.length > 0 && (
        <ul className={styles.values}>
          {shown.map((value) => {
            const source = around.sources.find(({ id }) => id === value.source);
            const isAway = source !== undefined && answers(source.reader) === false;
            return (
              <Value
                key={value.id}
                {...{ value, reads, isAway }}
                isSaid={isEditor || lacks !== undefined}
                from={source?.title ?? value.source}
              />
            );
          })}
        </ul>
      )}
      {shown.length < all.length && (
        <Button kind="bare" onClick={() => setAll(true)}>{`Show ${all.length - shown.length} more`}</Button>
      )}
    </Group>
  );
}
