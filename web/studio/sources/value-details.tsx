import { useEffect, useState } from "react";
import { own } from "../../engine/own.ts";
import type { WireValue } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { Uses } from "../draw/uses.tsx";
import { orNone, put } from "../files/fields.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { Line } from "../form/line.tsx";
import { replace } from "../frame/address.ts";
import { warnMe } from "../frame/warn.ts";
import { theLive } from "../live.ts";
import { sortOf } from "../pick/condition/sentence.ts";
import { useUses } from "../pick/connection/known.ts";
import { useWritten } from "../pick/value/written.ts";
import { ClearOne } from "./clear.tsx";
import { Minute } from "./minute.tsx";
import { ago, useTick } from "./tick.ts";
import styles from "./value-details.module.css";

/** How many rows of a list are shown. */
const ROWS = 20;

/** What is in a list now: each by its name, with what is known of it. */
function InList({ value, rows }: { value: WireValue; rows: Record<string, unknown>[] }) {
  const { key = "id", fields = {} } = value;
  const written = useWritten();
  const about = (row: Record<string, unknown>) =>
    Object.entries(fields).flatMap(([id, field]) => {
      const isSaid = id !== key && id !== "name" && row[id] !== null && row[id] !== undefined;
      return isSaid ? [`${field.label ?? id}: ${written(row[id], field)}`] : [];
    });
  if (rows.length === 0) return <p className={styles.dim}>No data yet.</p>;
  return (
    <ul className={styles.rows}>
      {rows.slice(0, ROWS).map((row, i) => (
        <li key={String(row[key] ?? i)}>
          <b>{String(row.name ?? row[key] ?? i + 1)}</b>
          <small>{about(row).join(" · ")}</small>
        </li>
      ))}
      {rows.length > ROWS && <li className={styles.dim}>And {rows.length - ROWS} more.</li>}
    </ul>
  );
}

/** A name of the user's own, and only in the settings: what reads the value goes on by its id. */
function OwnName({ value }: { value: WireValue }) {
  const { file, ...settings } = useFile("settings");
  const { id, label, given = label } = value;
  const now = own(settings.doc?.names, id);
  const trouble = troubleOf(settings);
  const change = (name: string | undefined) =>
    file.change((doc) => put(doc, "names", orNone(put(doc.names ?? {}, id, name))), {
      as: `names.${id}`,
      isTyped: name !== undefined,
    });
  return (
    <>
      <Line
        label="Display name"
        isTall
        hint="Changes the display name everywhere. Screens and rules still work."
        onReset={now === undefined ? undefined : () => change(undefined)}
      >
        <Text
          value={now ?? ""}
          placeholder={now === undefined ? given : `Original name · ${given}`}
          maxLength={60}
          disabled={!settings.doc}
          onChange={({ target }) => change(target.value.trim() === "" ? undefined : target.value)}
        />
      </Line>
      {trouble && <Note kind="alert">{trouble}</Note>}
    </>
  );
}

function UsedBy({ id }: { id: string }) {
  const found = useUses(`/api/value-uses?${new URLSearchParams({ name: id })}`);
  if (!found) return null;
  const { uses, unsure } = found;
  return (
    <Group title="Used in">
      {uses.length > 0 ? <Uses uses={uses} open /> : <p className={styles.dim}>Not in use.</p>}
      {unsure.length > 0 && (
        <Note kind="alert">
          Couldn't check usage in the following items.
          <Uses uses={unsure} />
        </Note>
      )}
    </Group>
  );
}

interface Props {
  value: WireValue;
  /** The title of its source. */
  from: string;
  onClose: () => void;
  onCleared: () => void;
}

/** One value: what it is now and was in the last minute, what the user calls it, and where it is used. */
export function ValueDetails({ value, from, onClose, onCleared }: Props) {
  const { id, label, given } = value;
  const live = theLive();
  const written = useWritten();
  const [now, setNow] = useState<unknown>(() => live.get(id));
  useEffect(() => live.listen(id, (_, next) => setNow(next)), [live, id]);
  useTick();
  const keeps = value.history || Object.values(value.fields ?? {}).some(({ history }) => history);
  const isDrawn = value.type === "number" || value.type === "bool";
  return (
    <Details title={label} about={from} onClose={onClose}>
      <Group>
        <div className={styles.now}>
          <strong>{written(now, value)}</strong>
          <small>{now === undefined || now === null ? "No current source" : `Read: ${ago(live.age(id))}`}</small>
        </div>
        {isDrawn && <Minute value={value} />}
        {/* A list or a picture is nothing to be warned of at a press. */}
        {["number", "switch", "text"].includes(sortOf(value.type ?? "number", now)) && (
          <Button
            icon="alert"
            onClick={() => {
              // The back button leads to this value again, and not only to the list.
              replace("sources", "values", "open", id);
              warnMe(id);
            }}
          >
            Create alert
          </Button>
        )}
        {value.type === "list" && Array.isArray(now) && <InList value={value} rows={now} />}
      </Group>
      <Group>
        <OwnName value={value} />
        <dl className={styles.facts}>
          {given && (
            <div>
              <dt>Original name</dt>
              <dd>{given}</dd>
            </div>
          )}
          <div>
            <dt>Permanent ID</dt>
            <dd>
              <code>{id}</code>
            </dd>
          </div>
        </dl>
      </Group>
      <UsedBy id={id} />
      {keeps && (
        <Group title="History">
          <p className={styles.dim}>Readings are stored on this PC for graphs, minimums and maximums.</p>
          <ClearOne id={id} label={label} onCleared={onCleared} />
        </Group>
      )}
    </Details>
  );
}
