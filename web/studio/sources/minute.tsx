import { useState } from "react";
import type { WireValue } from "../../formats/types.ts";
import { useReadings } from "../pick/value/readings.ts";
import { stepsOf } from "../pick/value/steps.ts";
import { useWritten } from "../pick/value/written.ts";
import styles from "./minute.module.css";

const MINUTE = 60_000;

/** The last minute of a number or a switch: what was kept of it, and from then on each change. Drawn again by whoever shows it. */
export function Minute({ value }: { value: WireValue }) {
  const { id, history } = value;
  const written = useWritten();
  const readings = useReadings(id, history, 1);
  const [since] = useState(Date.now);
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
