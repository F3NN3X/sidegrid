import { useState } from "react";
import { Button, Buttons } from "../../ui/button.tsx";
import { openSettings } from "./app.ts";
import { useServerStatus } from "./server-status.ts";
import { Corner } from "./update/card.tsx";

/** What the server has to say to the user, which Settings says too. Closed, it comes back for something else. */
export function ServerNotes() {
  const notes = useServerStatus()?.notes ?? [];
  const [closed, setClosed] = useState<string[]>([]);
  const left = notes.filter((note) => !closed.includes(note));
  if (left.length === 0) return null;
  const close = () => setClosed(notes);
  return (
    <Corner label="Needs attention">
      {left.map((note) => (
        <p key={note}>{note}</p>
      ))}
      <Buttons>
        <Button kind="bare" onClick={close}>
          Close
        </Button>
        <Button
          onClick={() => {
            close();
            openSettings();
          }}
        >
          Open Settings
        </Button>
      </Buttons>
    </Corner>
  );
}
