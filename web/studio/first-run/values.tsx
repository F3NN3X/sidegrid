import { useLayoutEffect, useRef, useState } from "react";
import { Row, Rows } from "../../ui/rows.tsx";
import { useKnown } from "../draw/around.ts";
import { Waiting } from "../frame/waiting.tsx";
import { useConnected } from "../pick/connection/known.ts";
import { type OpenForm, SensorForm } from "../pick/sensors/form.tsx";
import { Sensors } from "../pick/sensors/sensors.tsx";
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
export function Values() {
  const known = useKnown() ?? [];
  const states = useStates();
  const reads = useReads();
  const { known: connected, hasFailed, look } = useConnected(true);
  const [open, setOpen] = useState<OpenForm>();
  const [said, setSaid] = useState("");
  const which = open?.of;
  const form = useRef<HTMLDivElement>(null);
  // It comes below what was pressed, which can be the end of what is seen.
  useLayoutEffect(() => {
    if (!which) return;
    const before = document.activeElement;
    form.current?.querySelector<HTMLElement>('input, [role="radio"][aria-checked="true"]')?.focus();
    form.current?.scrollIntoView({ block: "nearest" });
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  }, [which]);
  if (!connected && !hasFailed) return <Waiting />;
  return (
    <>
      <Sensors
        infopanel={connected?.connections.find((one) => one.for === "infopanel")}
        isUnknown={!connected}
        count={known.filter(({ source }) => source === "sensors").length}
        said={said}
        open={open}
        onOpen={setOpen}
      />
      {open && (
        <div ref={form} className={styles.form}>
          <SensorForm
            key={open.of}
            open={open}
            connections={connected?.connections ?? []}
            kinds={connected?.kinds ?? []}
            onDone={() => setOpen(undefined)}
            onChange={(say = "") => {
              setSaid(say);
              void look();
            }}
          />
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
