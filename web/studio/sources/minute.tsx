import { useEffect, useRef, useState } from "react";
import type { WireHistory, WireValue } from "../../formats/types.ts";
import { theLive } from "../live.ts";
import { useWritten } from "../pick/value/written.ts";
import { ask } from "../server.ts";
import styles from "./minute.module.css";
import { type Reading, stepsOf } from "./steps.ts";

const MINUTE = 60_000;

/** What is drawn of a value: on is 1 and off is 0. */
const numberOf = (value: unknown) => {
  if (typeof value === "boolean") return Number(value);
  return typeof value === "number" && Number.isFinite(value) ? value : null;
};

async function kept(id: string): Promise<Reading[]> {
  const answer = await ask(`/api/history?${new URLSearchParams({ name: id, span: "1" })}`);
  if (!answer.ok) return [];
  const { to, points } = (await answer.json()) as WireHistory;
  // By the page's clock.
  const off = Date.now() - to;
  return points.map(([at, , mean]) => ({ at: (at ?? 0) + off, value: mean ?? null }));
}

/** The last minute of a number or a switch: what was kept of it, and from then on each change. Drawn again by whoever shows it. */
export function Minute({ value }: { value: WireValue }) {
  const { id, history } = value;
  const written = useWritten();
  const readings = useRef<Reading[]>([]);
  const [since] = useState(Date.now);
  useEffect(() => {
    let isOver = false;
    readings.current = [];
    const stop = theLive().listen(id, (_, next) => {
      const at = Date.now();
      const from = readings.current.findLastIndex((one) => one.at <= at - MINUTE);
      // The last from before is what it was when the minute began.
      readings.current = [...readings.current.slice(Math.max(from, 0)), { at, value: numberOf(next) }];
    });
    if (history)
      kept(id)
        .then((before) => {
          const first = readings.current[0]?.at ?? Date.now();
          if (!isOver) readings.current = [...before.filter(({ at }) => at < first), ...readings.current];
        })
        // Then it begins now.
        .catch(() => {});
    return () => {
      isOver = true;
      stop();
    };
  }, [id, history]);
  const now = Date.now();
  const { path, least, most } = stepsOf(readings.current, now - MINUTE, now);
  const isNew = !history && now - since < MINUTE;
  const words = (number: number) => written(value.type === "bool" ? number > 0 : number, value);
  return (
    <figure className={styles.minute}>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label="The last minute">
        <path d={path} />
      </svg>
      <figcaption>
        <span>{isNew ? "The last minute, from when you opened this" : "The last minute"}</span>
        {least !== undefined && most !== undefined && value.type === "number" && (
          <span>{words(least) === words(most) ? words(most) : `${words(least)} to ${words(most)}`}</span>
        )}
      </figcaption>
    </figure>
  );
}
