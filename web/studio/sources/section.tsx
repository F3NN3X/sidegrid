import { useEffect, useState } from "react";
import { Button } from "../../ui/button.tsx";
import type { IconName } from "../../ui/icon.tsx";
import { Entry } from "../../ui/list.tsx";
import { go, replace } from "../frame/address.ts";
import { Layout } from "../frame/layout.tsx";
import { SECTIONS, type SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { leave } from "../frame/unsaved.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { ConnectionForm } from "../pick/connection/form.tsx";
import { useConnected, useList } from "../pick/connection/known.ts";
import { type OpenForm, RustPanelForm, SensorForm } from "../pick/sensors/form.tsx";
import { Agents } from "./agents.tsx";
import { ClearAll } from "./clear.tsx";
import { Connections, DeckConnections, type Open, RUST_PANEL } from "./connections.tsx";
import { Decks } from "./decks.tsx";
import { Overview } from "./overview.tsx";
import styles from "./section.module.css";
import { SourceDetails } from "./source-details.tsx";
import { ValueDetails } from "./value-details.tsx";
import { Values } from "./values.tsx";

const PARTS = ["overview", ...(SECTIONS.find(({ id }) => id === "sources")?.parts ?? [])];
/** Where what is connected can be changed. */
const CONNECTED = ["connections", "decks"];

/**
 * Where the values come from. The address says what is shown: `#sources`, `#sources/connections`, or `#sources/values/pc` for those of one
 * source. `#sources/connections/add/<for>` and `…/open/<id>` open a form, and are only for getting there.
 */
export default function Sources({ rest: [asked = "overview", which, whose] }: SectionProps) {
  const part = PARTS.includes(asked) ? asked : "overview";
  const { known, look } = useConnected(part === "overview" || CONNECTED.includes(part));
  const list = useList(part === "values" || part === "overview");
  const [open, setOpen] = useState<Open>();
  const [sensorForm, setSensorForm] = useState<OpenForm>();
  /** What is left to do for a connection that was removed. */
  const [said, setSaid] = useState("");
  const [chosen, setChosen] = useState<string>();
  const [isClearing, setClearing] = useState(false);
  /** How often a history was cleared here: what is drawn of it begins again. */
  const [cleared, setCleared] = useState(0);

  const kind = open && known?.kinds.find((k) => k.for === open.for);
  const saved = known?.connections.find((c) => c.id === open?.id);
  const deck = known?.connections.find((c) => known.kinds.some((kind) => kind.for === c.for && kind.decks));
  useEffect(() => {
    if (part !== asked) replace("sources");
  }, [part, asked]);
  useEffect(() => {
    if (part !== "values" || which !== "open" || !whose) return;
    setChosen(whose);
    replace("sources", "values");
  }, [part, which, whose]);
  useEffect(() => {
    if (part !== "connections" || !which || !known) return;
    const one = known.connections.find(({ id }) => id === whose);
    if (which === "add" && whose) setOpen({ for: whose });
    if (which === "open" && one) setOpen({ id: one.id, for: one.for });
    replace("sources", "connections");
  }, [part, which, whose, known]);
  // A form belongs to its part, and doesn't wait for the user to come back there.
  if (open && !CONNECTED.includes(part)) setOpen(undefined);
  if (sensorForm && part !== "overview") setSensorForm(undefined);
  if (chosen && part !== "values") setChosen(undefined);

  const openOther = (next: Open) => {
    if (next.id === open?.id && next.for === open?.for) return;
    leave(() => setOpen(next));
  };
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
      {entry("overview", "sources", "Overview")}
      {entry("connections", "link", "Connections", known?.connections.length)}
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
  const form = open && CONNECTED.includes(part) && kind && (!open.id || saved) && (
    <ConnectionForm
      // Another form when signing in begins or ends: what is saved is another one then too.
      key={`${open.id ?? "new"} ${kind.for} ${open.begun} ${saved?.signIn}`}
      kind={kind}
      saved={saved}
      onDone={() => {
        setOpen(undefined);
        void look();
      }}
      onSaved={(say) => {
        setOpen(undefined);
        void gone(say);
        // What a new one is for comes next.
        if (kind.decks && !open.id) replace("sources", "decks");
      }}
      onChange={look}
      onGone={(say) => {
        // By now another one can be open.
        setOpen((now) => (now?.id === open.id ? undefined : now));
        void gone(say);
      }}
      onSignIn={async ({ id, toDo, said }) => {
        // First what is saved now: the form begins with that.
        await look();
        setOpen((now) => now && { id, for: now.for, toDo, said, begun: (now.begun ?? 0) + 1 });
      }}
      toDo={open.toDo}
      wasSaid={open.said}
    />
  );
  const value = list?.values.find(({ id }) => id === chosen);
  const source = part === "values" ? list?.sources.find(({ id }) => id === which) : undefined;
  const details =
    form ||
    (open?.for === RUST_PANEL && part === "connections" && <RustPanelForm onDone={() => setOpen(undefined)} />) ||
    (sensorForm && known && (
      <SensorForm
        key={`${sensorForm.of} ${sensorForm.chooses}`}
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
        count={list?.values.filter((one) => one.source === source.id).length ?? 0}
      />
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
    const shown = { known, said, open, onOpen: openOther, onGone: gone };
    if (part === "connections") return <Connections {...shown} />;
    if (part === "decks")
      return <DeckConnections {...shown}>{deck && <Decks connection={deck} onChange={look} />}</DeckConnections>;
    return list && <Overview list={list} known={known} said={said} open={sensorForm} onOpen={setSensorForm} />;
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
