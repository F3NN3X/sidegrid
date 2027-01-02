import { type ReactNode, useEffect, useMemo, useState } from "react";
import type { WireAgents, WireValueList } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Card, Cards } from "../../ui/cards.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { go } from "../frame/address.ts";
import { theLive } from "../live.ts";
import type { Known } from "../pick/connection/known.ts";
import { IconSign } from "../pick/icon/icon.tsx";
import type { OpenForm } from "../pick/sensors/form.tsx";
import { isOwn } from "../pick/sensors/own.ts";
import { Sensors } from "../pick/sensors/sensors.tsx";
import { SENSORS, useStates } from "../pick/sensors/states.ts";
import { ask } from "../server.ts";
import { WhichAuto } from "./auto.tsx";
import { cardsOf, type Group, INFOPANEL, type Opens, type Shown } from "./cards.ts";
import type { Open } from "./connection-details.tsx";
import { EnergyPrice } from "./energy.tsx";
import part from "./part.module.css";
import { finds, Search } from "./search.tsx";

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

/** What says by a value whether its program runs: its source goes on without it. */
const SAYS: readonly [source: string, value: string][] = [["wavelink", "wavelink.connected"]];

function useAway(): ReadonlySet<string> {
  const [away, setAway] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    const ends = SAYS.map(([source, value]) =>
      theLive().listen(value, (_, is) =>
        setAway((now) => {
          if ((is === false) === now.has(source)) return now;
          return new Set(is === false ? [...now, source] : [...now].filter((one) => one !== source));
        }),
      ),
    );
    return () => {
      for (const end of ends) end();
    };
  }, []);
  return away;
}

type Filter = "all" | Group;
const GROUPS: readonly { value: Group; title: string; lead?: string }[] = [
  { value: "needs", title: "Needs attention" },
  { value: "connected", title: "Connected" },
  { value: "quiet", title: "No data" },
  {
    value: "free",
    title: "Not connected yet",
    lead: "Your accounts, apps and servers. A key or password is sent only to the address you enter it for, and is never shown again.",
  },
];
/** What the sensors of this PC are found by. */
const OF_SENSORS =
  "Sensors of this PC Rust Panel InfoPanel 2 processor graphics card memory drives fans games batteries";

/** What the details are about. */
export interface Chosen {
  open?: Open;
  sensors?: OpenForm;
  source?: string;
}

interface Props {
  list: WireValueList;
  known: Known;
  /** What is left to do for a connection that was changed or removed. */
  said: string;
  chosen: Chosen;
  onChoose: (chosen: Chosen) => void;
  onSensors: (form?: OpenForm) => void;
}

/** What a press on one that isn't there yet is for. */
function hintOf(opens: Opens): ReactNode {
  if (opens.is === "agents") return "Set up";
  return (
    opens.is === "new" && (
      <>
        <Icon name="plus" />
        Add
      </>
    )
  );
}

/** Whether the details are about what this card opens. */
function isOn(opens: Opens, { open, source }: Chosen): boolean {
  if (opens.is === "connection") return open?.id === opens.id;
  if (opens.is === "source") return source === opens.id;
  return opens.is === "new" && open !== undefined && !open.id && open.for === opens.for;
}

/** Where the values come from: the sensors, what the user is connected to, and what can be. What needs the user comes first. */
export function Overview({ list, known, said, chosen, onChoose, onSensors }: Props) {
  const states = useStates();
  const agentsOn = useAgentsOn();
  const away = useAway();
  const [typed, setTyped] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const counts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const { source } of list.values) counts.set(source, (counts.get(source) ?? 0) + 1);
    return counts;
  }, [list]);
  // How each of the two programs is doing is said where they are chosen.
  const sources = list.sources.filter(({ id, reader }) => reader !== SENSORS && !isOwn(id));
  const hasSensors = list.sources.some(({ reader }) => reader === SENSORS);
  const isFound = finds(typed);
  const titleOf = ({ opens }: Shown) => "for" in opens && known.kinds.find((kind) => kind.for === opens.for)?.title;
  const cards = cardsOf({ sources, counts, states, known, away, agentsOn }, hasSensors).filter((one) =>
    isFound(one.title, titleOf(one) || undefined),
  );
  /** The sensors are one more of them. */
  const ofSensors: Group | undefined =
    hasSensors && isFound(OF_SENSORS) ? (states[SENSORS]?.state === "stopped" ? "needs" : "connected") : undefined;
  const countOf = (group: Group) => cards.filter((one) => one.group === group).length + Number(ofSensors === group);
  const isShown = (group: Group) => filter === "all" || filter === group;
  const open = (opens: Opens) => {
    if (opens.is === "agents") return go("sources", "agents");
    if (opens.is === "source") return onChoose({ source: opens.id });
    onChoose({ open: opens.is === "new" ? { for: opens.for } : { id: opens.id, for: opens.for } });
  };
  const hasSensorsShown = ofSensors !== undefined && isShown(ofSensors);
  /** Beside the details there is room for one, and what each says of itself is in line. */
  const isOne = Boolean(chosen.open || chosen.sensors || chosen.source);
  const isEmpty = !hasSensorsShown && !cards.some(({ group }) => isShown(group));
  return (
    <Parts>
      {known.note && <Note kind="alert">{known.note}</Note>}
      {said && <Note kind="alert">{said}</Note>}
      <div className={part.tools}>
        <Search label="Search sources" placeholder="Search by name" value={typed} onValue={setTyped} />
        <Choice
          className={part.filter}
          aria-label="State"
          value={filter}
          options={[
            { value: "all", title: `All states (${cards.length + Number(ofSensors !== undefined)})` },
            ...GROUPS.map(({ value, title }) => ({ value, title: `${title} (${countOf(value)})` })),
          ]}
          onChange={({ target }) => setFilter(target.value as Filter)}
        />
      </div>
      {hasSensorsShown && (
        <Sensors
          infopanel={known.connections.find((one) => one.for === INFOPANEL)}
          count={counts.get("sensors") ?? 0}
          open={chosen.sensors}
          onOpen={onSensors}
        />
      )}
      {hasSensorsShown && states[SENSORS]?.state === "ok" && <WhichAuto />}
      {hasSensorsShown && states[SENSORS]?.state === "ok" && <EnergyPrice />}
      {isEmpty &&
        (typed ? (
          <Empty icon="search" title="No matches">
            <p>Find more data source packages in Marketplace.</p>
            <Button onClick={() => setTyped("")}>Show all</Button>
          </Empty>
        ) : (
          <Empty icon="check" title={filter === "needs" ? "No issues found" : "No matching sources"}>
            <Button onClick={() => setFilter("all")}>Show all</Button>
          </Empty>
        ))}
      {GROUPS.map(({ value, title, lead }) => {
        const own = cards.filter(({ group }) => group === value);
        if (own.length === 0 || !isShown(value)) return null;
        return (
          <section key={value} aria-label={title}>
            <h2>{title}</h2>
            {lead && <p className={part.lead}>{lead}</p>}
            <Cards label={title} small={value === "free"} isOne={isOne}>
              {own.map(({ id, icon, opens, group: _, ...one }) => (
                <Card
                  key={id}
                  {...one}
                  isFlat={value === "quiet"}
                  icon={<IconSign icon={icon} />}
                  hint={hintOf(opens)}
                  on={isOn(opens, chosen)}
                  onOpen={() => open(opens)}
                />
              ))}
            </Cards>
          </section>
        );
      })}
    </Parts>
  );
}
