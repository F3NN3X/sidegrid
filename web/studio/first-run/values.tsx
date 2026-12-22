import { useLayoutEffect, useRef, useState } from "react";
import { Row, Rows } from "../../ui/rows.tsx";
import type { Around } from "../draw/around.ts";
import { SensorForm, Sensors } from "../pick/sensors/sensors.tsx";
import { SENSORS, useStates } from "../pick/sensors/states.ts";
import { type Reads, useNow, useReads } from "../pick/value/now.ts";
import styles from "./first-run.module.css";

/** Some that say something to everybody. The time is always there. */
const SOME = ["now", "cpu.load", "cpu.temp", "gpu.load", "gpu.temp", "memory.load", "media.title"];

/** Nothing, as long as it says nothing. */
function Now({ id, title, reads }: { id: string; title: string; reads: Reads }) {
  const now = useNow(id, reads);
  return now ? <Row state="ok" title={title} actions={<span className={styles.now}>{now}</span>} /> : null;
}

/** What answers on this PC, and what helps when the sensors don't. */
export function Values({ around: { known } }: { around: Around }) {
  const states = useStates();
  const reads = useReads();
  const [isForm, setForm] = useState(false);
  const form = useRef<HTMLDivElement>(null);
  // It comes below what was pressed, which can be the end of what is seen.
  useLayoutEffect(() => {
    if (!isForm) return;
    const before = document.activeElement;
    form.current?.querySelector("input")?.focus();
    form.current?.scrollIntoView({ block: "nearest" });
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  }, [isForm]);
  return (
    <>
      <Sensors
        state={states[SENSORS]}
        count={known.filter(({ source }) => source === "sensors").length}
        isOpen={isForm}
        onOpen={() => setForm(true)}
      />
      {isForm && (
        <div ref={form} className={styles.form}>
          <SensorForm onDone={() => setForm(false)} />
        </div>
      )}
      <section>
        <h3>Right now</h3>
        <Rows label="Right now" small>
          {SOME.flatMap((id) => {
            const value = known.find((one) => one.id === id);
            return value ? [<Now key={id} id={id} title={value.label} reads={reads} />] : [];
          })}
        </Rows>
      </section>
      <p className={styles.dim}>
        {states[SENSORS]?.state !== "ok" &&
          "You can go on without sensors: widgets that need them wait, and say so. The time, music and volumes need none. "}
        Accounts, apps and servers of yours, such as OBS, a calendar or the weather, are connected in Data sources
        whenever you like.
      </p>
    </>
  );
}
