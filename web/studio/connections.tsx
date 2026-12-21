import { useCallback, useEffect, useState } from "react";
import type {
  WireConnection,
  WireConnectionKind,
  WireConnectionKinds,
  WireConnections,
  WireRemovedConnection,
  WireSignIn,
} from "../formats/types.ts";
import { ConnectionForm } from "./connection-form.tsx";
import { Decks } from "./decks.tsx";
import { ask, onServer, whyNot } from "./server.ts";
import type { Begun } from "./sign-in.tsx";

const EVERY = 2000;
const WORDS: Record<WireConnection["state"], string> = {
  ok: "Connected",
  waiting: "Waiting",
  off: "Off",
  key: "Enter the key again.",
  out: "Sign in.",
  wrong: "Doesn't work",
};

/** The form that is open. */
interface Open {
  /** None: it is a new one. */
  id?: string;
  for: string;
  /** What came of signing in, and how often that was started from here. */
  toDo?: WireSignIn;
  said?: string;
  begun?: number;
}

interface Known {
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

/** What Sidegrid is connected to, and what can be: accounts, apps and places in one list. */
export function Connections() {
  const [known, setKnown] = useState<Known>();
  const [open, setOpen] = useState<Open>();
  /** The id of the one that goes when the user says yes. */
  const [leaving, setLeaving] = useState<string>();
  const [removing, setRemoving] = useState(false);
  const [said, setSaid] = useState("");

  const look = useCallback(async () => {
    try {
      const now = await read();
      setKnown(now);
      // One that went in another window isn't asked about any more.
      setLeaving((id) => (now.connections.some((c) => c.id === id) ? id : undefined));
    } catch {
      // It is asked for again soon.
    }
  }, []);

  useEffect(() => {
    let there = false;
    const stop = onServer(() => {
      there = true;
      void look();
    });
    const timer = setInterval(() => there && void look(), EVERY);
    return () => {
      stop();
      clearInterval(timer);
    };
  }, [look]);

  const done = () => {
    setOpen(undefined);
    void look();
  };

  const signIn = async ({ id, toDo, said }: Begun) => {
    // First what is saved now: the form begins with that.
    await look();
    setOpen((now) => now && { id, for: now.for, toDo, said, begun: (now.begun ?? 0) + 1 });
  };

  const remove = async (id: string) => {
    setSaid("");
    // Signing out at the service can take some seconds.
    setRemoving(true);
    try {
      const answer = await ask(`/api/connections/${id}`, { method: "DELETE" });
      if (!answer.ok) setSaid(await whyNot(answer));
      // It is gone here, and there is something left to do at the service.
      else if (answer.status === 200) setSaid(((await answer.json()) as WireRemovedConnection).say);
    } catch {
      setSaid("The server doesn't answer.");
    }
    setRemoving(false);
    setLeaving(undefined);
    await look();
  };

  if (!known) return null;
  const kindOf = (id: string) => known.kinds.find((kind) => kind.for === id);
  const free = known.kinds.filter((kind) => !kind.one || !known.connections.some((c) => c.for === kind.for));
  const kind = open && kindOf(open.for);
  const saved = known.connections.find((c) => c.id === open?.id);
  return (
    <section>
      <h2>Data sources</h2>
      <p>A key or a password goes only to the address you enter it for.</p>
      {known.note && <p role="alert">{known.note}</p>}
      {said && <p role="alert">{said}</p>}
      <table>
        <tbody>
          {known.connections.map((connection) => (
            <tr key={connection.id}>
              <td>{connection.title}</td>
              <td>{kindOf(connection.for)?.title ?? connection.for}</td>
              <td>{connection.say ?? WORDS[connection.state]}</td>
              <td>
                {leaving === connection.id ? (
                  <>
                    Remove {connection.title}?{" "}
                    {connection.for === "steam" && "What it has kept of what you played goes too. "}
                    {kindOf(connection.for)?.decks && "Its decks stay in the Stream Deck app. "}
                    <button type="button" disabled={removing} onClick={() => remove(connection.id)}>
                      {removing ? "Removing…" : "Remove"}
                    </button>{" "}
                    <button type="button" disabled={removing} onClick={() => setLeaving(undefined)}>
                      Keep
                    </button>
                  </>
                ) : kindOf(connection.for) ? (
                  <button type="button" onClick={() => setOpen({ id: connection.id, for: connection.for })}>
                    Change
                  </button>
                ) : (
                  <button type="button" onClick={() => setLeaving(connection.id)}>
                    Remove
                  </button>
                )}
              </td>
            </tr>
          ))}
          {free.map((kind) => (
            <tr key={`new ${kind.for}`}>
              <td>{kind.title}</td>
              <td />
              <td />
              <td>
                <button type="button" onClick={() => setOpen({ for: kind.for })}>
                  Add
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {known.connections
        .filter((connection) => kindOf(connection.for)?.decks)
        .map((connection) => (
          <Decks key={connection.id} connection={connection} onChange={look} />
        ))}
      {kind && (!open?.id || saved) && (
        <ConnectionForm
          // Another form when signing in begins or ends: what is saved is another one then too.
          key={`${open?.id ?? "new"} ${kind.for} ${open?.begun} ${saved?.signIn}`}
          kind={kind}
          saved={saved}
          onDone={done}
          onChange={look}
          onRemove={() => setLeaving(open?.id)}
          onSignIn={signIn}
          toDo={open?.toDo}
          wasSaid={open?.said}
        />
      )}
    </section>
  );
}
