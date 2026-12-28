import { type RefObject, useState } from "react";
import type { WireConnection, WireConnectionKind, WireRemovedConnection } from "../../../formats/types.ts";
import { Ask } from "../../../ui/ask.tsx";
import { Note } from "../../../ui/note.tsx";
import { Uses } from "../../draw/uses.tsx";
import { ask, whyNot } from "../../server.ts";
import { useUses } from "./known.ts";

interface Props {
  connection: WireConnection;
  /** None: nothing here knows it any more. */
  kind?: WireConnectionKind;
  /** The button that was pressed. */
  by: RefObject<HTMLElement | null>;
  onKeep: () => void;
  /** It is gone. `say`: what is left to do at the service. */
  onGone: (say: string) => void;
}

/** Asks whether a connection goes, and takes it away. */
export function RemoveQuestion({ connection, kind, by, onKeep, onGone }: Props) {
  const [removing, setRemoving] = useState(false);
  const [said, setSaid] = useState("");
  const { uses = [], unsure = [] } = useUses(`/api/connections/${connection.id}/uses`) ?? {};
  const remove = async () => {
    // Signing out at the service can take some seconds.
    setRemoving(true);
    setSaid("");
    try {
      const answer = await ask(`/api/connections/${connection.id}`, { method: "DELETE" });
      if (answer.ok) return onGone(answer.status === 200 ? ((await answer.json()) as WireRemovedConnection).say : "");
      setSaid(await whyNot(answer));
    } catch {
      setSaid("Server not responding. Check that Sidegrid is running.");
    }
    setRemoving(false);
  };
  return (
    <Ask by={by} yes={removing ? "Removing…" : "Remove"} busy={removing} onYes={remove} onNo={onKeep}>
      <p>
        Remove {connection.title}? {connection.for === "steam" && "Also deletes saved play history. "}
        {kind?.decks && "Decks remain in the Stream Deck app. "}
      </p>
      {uses.length > 0 && (
        <>
          <p>These items will stop receiving data.</p>
          <Uses uses={uses} />
        </>
      )}
      {unsure.length > 0 && (
        <>
          <p>Couldn't check usage in these items.</p>
          <Uses uses={unsure} />
        </>
      )}
      {said && <Note kind="alert">{said}</Note>}
    </Ask>
  );
}
