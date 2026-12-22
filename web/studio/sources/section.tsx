import { useCallback, useEffect, useState } from "react";
import type { WireConnection, WireConnectionKind, WireConnectionKinds, WireConnections } from "../../formats/types.ts";
import { Entry } from "../../ui/list.tsx";
import { go, replace } from "../frame/address.ts";
import { useEvery } from "../frame/every.ts";
import { Layout } from "../frame/layout.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { leave } from "../frame/unsaved.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { ask } from "../server.ts";
import { Agents } from "./agents.tsx";
import { ConnectionForm, FORM } from "./connection-form.tsx";
import { Connections, type Open } from "./connections.tsx";
import { Values } from "./values.tsx";

const EVERY = 2000;
const PARTS = ["connections", "agents", "values"];

export interface Known {
  /** What is wrong with all of them. */
  note?: string;
  connections: WireConnection[];
  kinds: WireConnectionKind[];
}

async function read(): Promise<Known> {
  const [connections, kinds] = await Promise.all([ask("/api/connections"), ask("/api/connection-kinds")]);
  if (!connections.ok || !kinds.ok) throw new Error("not now");
  return { ...((await connections.json()) as WireConnections), ...((await kinds.json()) as WireConnectionKinds) };
}

/** Where the values come from: what Sidegrid is connected to, the coding agents, and every value as it is now. */
export default function Sources({ rest: [part = "connections"] }: SectionProps) {
  const [known, setKnown] = useState<Known>();
  const [open, setOpen] = useState<Open>();
  /** What is left to do for a connection that was removed. */
  const [said, setSaid] = useState("");

  const look = useCallback(async () => {
    try {
      setKnown(await read());
    } catch {
      // It is asked for again soon.
    }
  }, []);
  useEvery(EVERY, look);

  const kind = open && known?.kinds.find((k) => k.for === open.for);
  const saved = known?.connections.find((c) => c.id === open?.id);
  const isKnown = PARTS.includes(part);
  useEffect(() => {
    if (!isKnown) replace("sources");
  }, [isKnown]);
  const isAbout = (id: string) => part === id || (id === "connections" && !isKnown);
  // The form belongs to the connections, and doesn't wait for the user to come back to them.
  if (open && !isAbout("connections")) setOpen(undefined);

  const openOther = (next: Open) => {
    if (next.id === open?.id && next.for === open?.for) return;
    leave(() => setOpen(next), { whose: FORM });
  };
  const gone = async (say: string) => {
    setSaid(say);
    await look();
  };
  const list = (
    <>
      <Entry
        icon="link"
        title="Connections"
        count={known?.connections.length || undefined}
        on={isAbout("connections")}
        onChoose={() => go("sources")}
      />
      <Entry icon="agents" title="Coding agents" on={isAbout("agents")} onChoose={() => go("sources", "agents")} />
      <Entry icon="list" title="All values" on={isAbout("values")} onChoose={() => go("sources", "values")} />
    </>
  );
  const form = open && isAbout("connections") && kind && (!open.id || saved) && (
    <ConnectionForm
      // Another form when signing in begins or ends: what is saved is another one then too.
      key={`${open.id ?? "new"} ${kind.for} ${open.begun} ${saved?.signIn}`}
      kind={kind}
      saved={saved}
      onDone={() => {
        setOpen(undefined);
        void look();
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
  return (
    <>
      <Top title="Data sources" about="Where the values come from" />
      <Layout list={list} details={form || undefined} detailsOf={open && `${open.id ?? "new"} ${open.for}`}>
        {isAbout("agents") ? (
          <Agents />
        ) : isAbout("values") ? (
          <Values />
        ) : known ? (
          <Connections known={known} said={said} open={open} onOpen={openOther} onGone={gone} onChange={look} />
        ) : (
          <Waiting />
        )}
      </Layout>
    </>
  );
}
