import { useEffect, useState } from "react";
import type { WireAddedConnection, WireConnection, WireSignIn, WireTypedConnection } from "../../../formats/types.ts";
import { Note } from "../../../ui/note.tsx";
import { ask, send, whyNot } from "../../server.ts";

/** What came of the button: which connection it is, and what the user has to do now, or why it isn't on. */
export interface Begun {
  id: string;
  toDo?: WireSignIn;
  said?: string;
}

/** Saves what was typed, and starts signing in to it. When it can't be saved: why. */
export async function signIn(id: string | undefined, body: WireTypedConnection): Promise<Begun | string> {
  const saved = await (id ? send("PUT", `/api/connections/${id}`, body) : send("POST", "/api/connections", body));
  if (!saved.ok) return whyNot(saved);
  const own = id ?? ((await saved.json()) as WireAddedConnection).id;
  try {
    const begun = await ask(`/api/connections/${own}/sign-in`, { method: "POST" });
    if (!begun.ok) return { id: own, said: await whyNot(begun) };
    return { id: own, toDo: (await begun.json()) as WireSignIn };
  } catch {
    return { id: own, said: "Server not responding. Check that Sidegrid is running." };
  }
}

/** What the user has to do for a sign-in that is on: also when the form was closed since, and is open again. */
export function useToDo(saved: WireConnection | undefined, begun: WireSignIn | undefined): WireSignIn | undefined {
  const [found, setFound] = useState<WireSignIn>();
  const id = saved?.signIn && !begun ? saved.id : undefined;
  useEffect(() => {
    if (!id) return;
    let isOpen = true;
    const look = async () => {
      const answer = await ask(`/api/connections/${id}/sign-in`);
      const toDo = answer.ok ? ((await answer.json()) as WireSignIn) : undefined;
      if (isOpen) setFound(toDo);
    };
    // Without it the user can start again.
    look().catch(() => {});
    return () => {
      isOpen = false;
    };
  }, [id]);
  return saved?.signIn ? (begun ?? found) : undefined;
}

/** What the user has to do on the service's page, or in its program. */
export function ToDo({ toDo }: { toDo: WireSignIn }) {
  return (
    <Note kind="status">
      <p>{toDo.say}</p>
      {toDo.code && <strong data-copy>{toDo.code}</strong>}
      {toDo.page && (
        <a href={toDo.page} target="_blank" rel="noreferrer">
          Open the page
        </a>
      )}
    </Note>
  );
}
