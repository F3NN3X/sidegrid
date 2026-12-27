import { useEffect, useMemo, useState } from "react";
import type { WireAgents, WireValueList } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { go } from "../frame/address.ts";
import type { Known } from "../pick/connection/known.ts";
import type { OpenForm } from "../pick/sensors/form.tsx";
import { Sensors } from "../pick/sensors/sensors.tsx";
import { SENSORS, useStates } from "../pick/sensors/states.ts";
import { ask } from "../server.ts";
import { WhichAuto } from "./auto.tsx";
import { overviewOf } from "./needs.ts";
import part from "./part.module.css";

/** Whether the coding agents are switched on. Nothing of theirs is read for it. */
function useAgentsOn(): boolean | undefined {
  const [on, setOn] = useState<boolean>();
  useEffect(() => {
    let isOver = false;
    ask("/api/agents")
      .then(async (answer) => {
        const known = answer.ok ? ((await answer.json()) as WireAgents) : undefined;
        if (!isOver) setOn(known?.on);
      })
      .catch(() => {});
    return () => {
      isOver = true;
    };
  }, []);
  return on;
}

interface Props {
  list: WireValueList;
  known: Known;
  /** What is left to do for a connection that was changed or removed. */
  said: string;
  /** The form of one of the sensor programs. */
  open?: OpenForm;
  onOpen: (form?: OpenForm) => void;
}

/** What gives values now, what doesn't, and the one thing that helps. */
export function Overview({ list, known, said, open, onOpen }: Props) {
  const states = useStates();
  const agentsOn = useAgentsOn();
  const { gives, needs, free } = overviewOf(list.sources, states, known, agentsOn);
  const counts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const { source } of list.values) counts.set(source, (counts.get(source) ?? 0) + 1);
    return counts;
  }, [list]);
  return (
    <Parts>
      {known.note && <Note kind="alert">{known.note}</Note>}
      {list.sources.some(({ reader }) => reader === SENSORS) && (
        <Sensors
          infopanel={known.connections.find((one) => one.for === "infopanel")}
          count={counts.get("sensors") ?? 0}
          said={said}
          open={open}
          onOpen={onOpen}
        />
      )}
      {states[SENSORS]?.state === "ok" && <WhichAuto />}
      {needs.length > 0 && (
        <section>
          <h2>Gives nothing now</h2>
          <Rows label="Gives nothing now">
            {needs.map(({ id, title, state, words, way }) => {
              const [name, ...to] = way ?? [];
              return (
                <Row
                  key={id}
                  state={state}
                  title={title}
                  about={words}
                  actions={
                    name && (
                      <Button aria-label={`${name}: ${title}`} onClick={() => go("sources", ...to)}>
                        {name}
                      </Button>
                    )
                  }
                />
              );
            })}
          </Rows>
        </section>
      )}
      {gives.length > 0 && (
        <section>
          <h2>Gives values</h2>
          <Rows label="Gives values" small>
            {gives.map(({ id, title, about, hidden }) => (
              <Row
                key={id}
                state="ok"
                title={title}
                tip={about}
                about={hidden && "Hidden where a value is chosen"}
                actions={
                  <Button aria-label={`Show the values: ${title}`} onClick={() => go("sources", "values", id)}>
                    {counts.get(id) ?? 0} values
                  </Button>
                }
              />
            ))}
          </Rows>
        </section>
      )}
      {free.length > 0 && (
        <section>
          <h2>Not connected yet</h2>
          <p className={part.lead}>Accounts, apps and servers of yours. Connect what you want to see, and no more.</p>
          <Rows label="Not connected yet" small>
            {free.map((kind) => (
              <Row
                key={kind.for}
                title={kind.title}
                actions={
                  <Button
                    aria-label={`Connect ${kind.title}`}
                    onClick={() => go("sources", "connections", "add", kind.for)}
                  >
                    Connect
                  </Button>
                }
              />
            ))}
          </Rows>
        </section>
      )}
    </Parts>
  );
}
