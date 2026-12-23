import { useEffect, useReducer } from "react";
import type { Alert, WireValue } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { useFormAround } from "../../form/around.tsx";
import { go } from "../../frame/address.ts";
import { isUnchosen } from "../../pick/condition/sentence.ts";
import { useNameOf } from "../../pick/value/now.ts";
import { useReadings } from "../../pick/value/readings.ts";
import { stepsOf } from "../../pick/value/steps.ts";
import { useWritten } from "../../pick/value/written.ts";
import styles from "./alerts.module.css";
import { drawnOf, valuesOf } from "./asks.ts";
import { useListened, usePast } from "./now.ts";
import { pastOf } from "./word.ts";

/** So far back the server looks too. */
const MINUTES = 5;
const SPAN = MINUTES * 60_000;

/** Whether its readings are kept. Of one in a list its field says so: `drives.c.load`. */
function hasHistory(known: readonly WireValue[], name: string): boolean {
  const own = known.find(({ id }) => id === name);
  if (own) return own.history === true;
  const list = known.find(({ id, fields }) => fields && name.startsWith(`${id}.`));
  return list?.fields?.[name.slice(name.lastIndexOf(".") + 1)]?.history === true;
}

interface GraphProps {
  name: string;
  begins: readonly number[];
  ends: readonly number[];
  /** When it would have come, in milliseconds before now. */
  ago: readonly number[];
}

/** The last five minutes of its value, with where the alert begins and is over across it. */
function Graph({ name, begins, ends, ago }: GraphProps) {
  const { names, known } = useFormAround();
  const written = useWritten();
  const isKept = hasHistory(known, name);
  const readings = useReadings(name, isKept, MINUTES);
  const [, again] = useReducer((count: number) => count + 1, 0);
  useEffect(() => {
    const timer = setInterval(again, 1000);
    return () => clearInterval(timer);
  }, []);
  const info = names.info(name);
  const now = Date.now();
  const limits = [...begins, ...ends];
  const { path, heights } = stepsOf(readings.current, now - SPAN, now, limits);
  const said = (all: readonly number[]) => all.map((limit) => written(limit, info)).join(" and ");
  return (
    <figure className={styles.graph}>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label="Its value in the last five minutes">
        {heights.map((y, i) => (
          <path
            // biome-ignore lint/suspicious/noArrayIndexKey: two limits can be the same number.
            key={i}
            data-line={i < begins.length ? "begins" : "ends"}
            d={`M0 ${y}H100`}
          />
        ))}
        {ago.map((ms) => (
          <path key={ms} data-line="came" d={`M${100 - (ms / SPAN) * 100} 0V100`} />
        ))}
        <path d={path} />
      </svg>
      <figcaption>
        <span>{isKept ? "The last five minutes" : "From when you opened this"}</span>
        {begins.length > 0 && <span data-line="begins">{`It comes at ${said(begins)}`}</span>}
        {ends.length > 0 && <span data-line="ends">{`Over at ${said(ends)}`}</span>}
        {ago.length > 0 && <span data-line="came">It would have come</span>}
      </figcaption>
    </figure>
  );
}

/** Its value and its limits as a graph, how often it would have come, and what is in the way of that. */
export function Warned({ alert }: { alert: Alert }) {
  const { names } = useFormAround();
  const nameOf = useNameOf();
  const isWaiting = isUnchosen(alert.when) || isUnchosen(alert.until);
  const past = usePast(isWaiting ? undefined : alert);
  useListened(valuesOf(alert));
  const drawn = drawnOf(alert);
  const { type, unit } = drawn ? names.info(drawn.value) : {};
  const isDrawn = drawn && (drawn.begins.length > 0 || type === "number" || type === "bool" || (!type && unit));
  const { lacks = [], holds, times = [], to = 0 } = past ?? {};
  const [lacking] = holds ? [] : lacks;
  return (
    <div className={styles.warned}>
      {isDrawn && (
        <Graph
          key={drawn.value}
          name={drawn.value}
          {...{ begins: drawn.begins, ends: drawn.ends }}
          ago={times.map((at) => to - at)}
        />
      )}
      <p role="status">
        {isWaiting
          ? "Once there is a number, it stands here how often it would have warned you."
          : past
            ? pastOf(alert, past, nameOf)
            : "Looking how often it would have warned you"}
      </p>
      {lacking && (
        <p className={styles.lacks}>
          <span>{`Nobody says what “${nameOf(lacking)}” is now. Until somebody does, it can't warn you.`}</span>
          <Button onClick={() => go("sources")}>Go to Data sources</Button>
        </p>
      )}
    </div>
  );
}
