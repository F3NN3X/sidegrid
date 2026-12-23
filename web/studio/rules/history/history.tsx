import { useMemo, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { Field } from "../../../ui/field.tsx";
import { Empty } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { useAround } from "../../draw/around.ts";
import { useFile } from "../../files/use.ts";
import { go } from "../../frame/address.ts";
import { Layout } from "../../frame/layout.tsx";
import { saveAs } from "../../frame/save-as.ts";
import { Top } from "../../frame/top.tsx";
import { Waiting } from "../../frame/waiting.tsx";
import { NONE } from "../alerts/changes.ts";
import { useAlertsNow } from "../alerts/now.ts";
import { useWords } from "../alerts/said.ts";
import { colorOf, SEVERITIES } from "../alerts/word.ts";
import { Tabs } from "../tabs.tsx";
import { csvOf, separatorOf, stampOf } from "./csv.ts";
import { endedOf, type Past } from "./ended.ts";
import styles from "./history.module.css";

const HOW = [{ value: "all", title: "All" }, ...SEVERITIES.map(({ value, title }) => ({ value, title }))] as const;
type How = (typeof HOW)[number]["value"];

/** The alerts there were: `#rules/history`. */
export function HistoryTab() {
  const { file: _, doc } = useFile("alerts", undefined, NONE);
  const said = useAlertsNow("");
  const words = useWords();
  const hour12 = useAround()?.units?.clock === "12";
  const [how, setHow] = useState<How>("all");
  const [tries, setTries] = useState(false);
  const when = useMemo(
    () => new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short", hour12 }),
    [hour12],
  );
  const timeOf = (at: number) => when.format(at);
  const all = said === "gone" ? undefined : said?.history;
  const shown = all?.filter((row) => (tries || !row.test) && (how === "all" || row.severity === how)) ?? [];
  const isThere = new Set(doc?.alerts.map(({ id }) => id));
  const save = () => {
    const head = ["Alert", "How serious", "What it said", "Began", "Ended", "Seen", "How it ended", "Try-out"];
    const stamp = (at: number | undefined) => (at === undefined ? "" : stampOf(at));
    const rows = shown.map((row) => [
      row.title,
      SEVERITIES.find(({ value }) => value === row.severity)?.title ?? row.severity,
      words(row.text),
      stamp(row.started),
      stamp(row.ended),
      stamp(row.seen),
      endedOf(row, stampOf),
      row.test ? "yes" : "no",
    ]);
    saveAs(
      `alerts ${stampOf(Date.now()).slice(0, 10)}.csv`,
      new Blob([csvOf([head, ...rows], separatorOf())], { type: "text/csv" }),
    );
  };
  return (
    <>
      <Top title="Rules" about="History">
        <span className={styles.space} />
        <Button
          icon="download"
          tip="The file has all that these alerts said, also what a notification said"
          disabled={shown.length === 0}
          onClick={save}
        >
          Save as CSV
        </Button>
      </Top>
      <Layout list={<Tabs on="history" />}>
        {said === "gone" ? (
          <Empty icon="alert" title="The server doesn't answer">
            <p>It is asked again and again.</p>
          </Empty>
        ) : !all ? (
          <Waiting />
        ) : all.length === 0 ? (
          <Empty icon="clock" title="No alert has come yet">
            <p>Each one that comes stands here, with how it ended.</p>
            <Button onClick={() => go("rules", "alerts")}>To the alerts</Button>
          </Empty>
        ) : (
          <div className={styles.middle} data-help="alerts/what-there-was">
            <header>
              <h2>History</h2>
              <p>The last 200 alerts that came, the newest first.</p>
            </header>
            <div className={styles.filters}>
              <Segments label="How serious" options={HOW} value={how} onValue={setHow} />
              <Field label="With try-outs" across>
                <Switch checked={tries} onChange={({ target }) => setTries(target.checked)} />
              </Field>
            </div>
            {shown.length === 0 ? (
              <p className={styles.dim}>None of these.</p>
            ) : (
              <ul className={styles.list} aria-label="History">
                {shown.map((row) => (
                  <li key={`${row.alert} ${row.started} ${row.test}`}>
                    <Row row={row} isThere={isThere.has(row.alert)} {...{ words, timeOf }} />
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </Layout>
    </>
  );
}

interface RowProps {
  row: Past;
  /** The alert is still there, to be opened. */
  isThere: boolean;
  words: ReturnType<typeof useWords>;
  timeOf: (at: number) => string;
}

function Row({ row, isThere, words, timeOf }: RowProps) {
  const { alert, title, severity, text, started, test } = row;
  const said = words(text);
  const how = [endedOf(row, timeOf), test && "A try-out"].filter(Boolean).join(" · ");
  const inside = (
    <>
      <Dot state={colorOf(severity)} />
      <span>
        <b>{title}</b>
        {said && said !== title && <span>{said}</span>}
        <small>{how}</small>
      </span>
      <time dateTime={new Date(started).toISOString()}>{timeOf(started)}</time>
    </>
  );
  if (!isThere) return <div className={styles.row}>{inside}</div>;
  return (
    <button type="button" className={styles.row} onClick={() => go("rules", "alerts", alert)}>
      {inside}
    </button>
  );
}
