import { useCallback, useEffect, useState } from "react";
import { Button } from "../../ui/button.tsx";
import type { IconName } from "../../ui/icon.tsx";
import { Entry } from "../../ui/list.tsx";
import { go, replace } from "../frame/address.ts";
import { Layout } from "../frame/layout.tsx";
import { SECTIONS, type SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { leave } from "../frame/unsaved.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { useConnected, useList } from "../pick/connection/known.ts";
import { type OpenForm, SensorForm } from "../pick/sensors/form.tsx";
import { SENSORS } from "../pick/sensors/states.ts";
import { Agents } from "./agents.tsx";
import { INFOPANEL, RUST_PANEL } from "./cards.ts";
import { ClearAll } from "./clear.tsx";
import { ConnectionDetails, type Open } from "./connection-details.tsx";
import { DeckConnections } from "./deck-connections.tsx";
import { Decks } from "./decks.tsx";
import { type Chosen, Overview } from "./overview.tsx";
import styles from "./section.module.css";
import { SourceDetails } from "./source-details.tsx";
import { ToValues } from "./to-values.tsx";
import { ValueDetails } from "./value-details.tsx";
import { Values } from "./values.tsx";

const PARTS = ["overview", ...(SECTIONS.find(({ id }) => id === "sources")?.parts ?? [])];
/** Where what is connected can be changed. */
const CONNECTED = ["overview", "decks"];

/**
 * Where the values come from. The address says what is shown: `#sources`, `#sources/decks`, or `#sources/values/pc` for those of one source.
 * `#sources/connections` leads to `#sources`, and `#sources/connections/add/<for>` and `…/open/<id>` open a form there.
 */
export default function Sources({ rest: [asked = "overview", which, whose] }: SectionProps) {
  const part = PARTS.includes(asked) && asked !== "connections" ? asked : "overview";
  const { known, look } = useConnected(CONNECTED.includes(part));
  const list = useList(part === "values" || part === "overview");
  // The details are about one of these.
  const [open, setOpen] = useState<Open>();
  const [sensorForm, setSensorForm] = useState<OpenForm>();
  const [shownSource, setShownSource] = useState<string>();
  /** What is left to do for a connection that was removed. */
  const [said, setSaid] = useState("");
  const [chosen, setChosen] = useState<string>();
  const [isClearing, setClearing] = useState(false);
  /** How often a history was cleared here: what is drawn of it begins again. */
  const [cleared, setCleared] = useState(0);

  const show = useCallback(({ open, sensors, source }: Chosen) => {
    setOpen(open);
    setSensorForm(sensors);
    setShownSource(source);
  }, []);
  const deck = known?.connections.find((c) => known.kinds.some((kind) => kind.for === c.for && kind.decks));
  useEffect(() => {
    if (!PARTS.includes(asked)) replace("sources");
  }, [asked]);
  useEffect(() => {
    if (part !== "values" || which !== "open" || !whose) return;
    setChosen(whose);
    replace("sources", "values");
  }, [part, which, whose]);
  useEffect(() => {
    if (asked !== "connections" || (which && !(known && list))) return;
    const one = known?.connections.find(({ id }) => id === whose);
    const of = which === "add" ? whose : which === "open" ? one?.for : undefined;
    // Those that the sensors can come from stand apart.
    const isApart = list?.sources.some(({ reader }) => reader === SENSORS);
    if (of === RUST_PANEL) show({ sensors: { of } });
    else if (of === INFOPANEL && isApart) show({ sensors: { of } });
    else if (of) show({ open: { id: one?.id, for: of } });
    replace("sources");
  }, [asked, which, whose, known, list, show]);
  // A form belongs to its part, and doesn't wait for the user to come back there.
  if (open && !CONNECTED.includes(part)) setOpen(undefined);
  if (sensorForm && part !== "overview") setSensorForm(undefined);
  if (shownSource && part !== "overview") setShownSource(undefined);
  if (chosen && part !== "values") setChosen(undefined);

  /** Something else in the details, once what is typed there can go. */
  const change = (next: Chosen) => {
    if (next.open && next.open.id === open?.id && next.open.for === open?.for) return;
    if (next.source && next.source === shownSource) return;
    leave(() => show(next));
  };
  const openOther = (next: Open) => change({ open: next });
  /** It is gone or another one. `say`: what is left to do at the service. */
  const gone = async (say: string) => {
    setSaid(say);
    await look();
  };
  const entry = (id: string, icon: IconName, title: string, count?: number) => (
    <Entry
      icon={icon}
      title={title}
      count={count || undefined}
      on={part === id && !(id === "values" && which)}
      onChoose={() => (id === "overview" ? go("sources") : go("sources", id))}
    />
  );
  const left = (
    <>
      {entry("overview", "sources", "Sources")}
      {deck && entry("decks", "widgets", "Decks")}
      {entry("agents", "agents", "Coding agents")}
      {entry("values", "list", "All values", list?.values.length)}
      {part === "values" && list && list.values.length > 0 && (
        <>
          <h2 className={styles.head}>Values of</h2>
          {list.sources.map(({ id, title, hidden }) => {
            const count = list.values.filter(({ source }) => source === id).length;
            if (count === 0) return null;
            const isOn = which === id;
            return (
              <Entry
                key={id}
                title={title}
                count={hidden ? "Hidden" : count}
                on={isOn}
                onChoose={() => go("sources", "values", id)}
              />
            );
          })}
        </>
      )}
    </>
  );
  const value = list?.values.find(({ id }) => id === chosen);
  const source = list?.sources.find(({ id }) => id === (part === "values" ? which : shownSource));
  const count = list?.values.filter((one) => one.source === source?.id).length ?? 0;
  const saved = known?.connections.find(({ id }) => id === open?.id);
  /** It can be gone since. */
  const isThere = open && known && (open.id ? saved : known.kinds.some((kind) => kind.for === open.for));
  const details =
    (isThere && (
      <ConnectionDetails
        open={open}
        known={known}
        list={part === "overview" ? list : undefined}
        onOpen={setOpen}
        onOther={openOther}
        onGone={gone}
        look={look}
      />
    )) ||
    (sensorForm && known && (
      <SensorForm
        key={sensorForm.of}
        open={sensorForm}
        connections={known.connections}
        kinds={known.kinds}
        onDone={() => setSensorForm(undefined)}
        onChange={(say = "") => gone(say)}
      />
    )) ||
    (value && (
      <ValueDetails
        key={`${value.id} ${cleared}`}
        value={value}
        from={list?.sources.find(({ id }) => id === value.source)?.title ?? value.source}
        onClose={() => setChosen(undefined)}
        onCleared={() => setCleared(cleared + 1)}
      />
    )) ||
    (source && (
      <SourceDetails
        key={source.id}
        source={source}
        count={count}
        onClose={part === "overview" ? () => setShownSource(undefined) : undefined}
      >
        {part === "overview" && (
          <>
            <ToValues of={source.id} count={count} />
            {source.id === "agents" && <Button onClick={() => go("sources", "agents")}>Set them up</Button>}
          </>
        )}
      </SourceDetails>
    ));

  const body = () => {
    if (part === "agents") return <Agents />;
    if (part === "values")
      return list ? (
        <Values
          key={which}
          list={list}
          source={which === "open" ? undefined : which}
          chosen={chosen}
          onChoose={setChosen}
        />
      ) : (
        <Waiting />
      );
    if (!known || (part === "overview" && !list)) return <Waiting />;
    if (part === "decks")
      return (
        <DeckConnections known={known} said={said} open={open} onOpen={openOther}>
          {deck && <Decks connection={deck} onChange={look} />}
        </DeckConnections>
      );
    return (
      list && (
        <Overview
          list={list}
          known={known}
          said={said}
          chosen={{ open, sensors: sensorForm, source: shownSource }}
          onChoose={change}
          // It asks by itself whether what is typed can go.
          onSensors={(sensors) => show({ sensors })}
        />
      )
    );
  };
  return (
    <>
      <Top title="Data sources" about="Where the values come from">
        {part === "values" && (
          <Button icon="trash" onClick={() => setClearing(true)}>
            Clear the history
          </Button>
        )}
      </Top>
      <Layout
        list={left}
        details={details || undefined}
        detailsOf={
          open ? `${open.id ?? "new"} ${open.for}` : sensorForm ? `sensors ${sensorForm.of}` : (chosen ?? source?.id)
        }
      >
        {body()}
      </Layout>
      {isClearing && <ClearAll onDone={() => setClearing(false)} onCleared={() => setCleared(cleared + 1)} />}
    </>
  );
}
