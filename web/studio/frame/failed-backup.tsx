import { useState } from "react";
import { Button, Buttons } from "../../ui/button.tsx";
import { useFailed } from "../pick/backup/failed.ts";
import { openSettings } from "./app.ts";
import { Corner } from "./update/card.tsx";

/** A backup on a schedule that wasn't made, or lacks something: nobody was there to see it. Closed, it comes back for another one. */
export function FailedBackup() {
  const trouble = useFailed();
  const [closed, setClosed] = useState<number>();
  if (!trouble || closed === trouble.since) return null;
  const close = () => setClosed(trouble.since);
  return (
    <Corner label="Scheduled backup">
      <p>{trouble.say}</p>
      <Buttons>
        <Button kind="bare" onClick={close}>
          Close
        </Button>
        <Button
          onClick={() => {
            close();
            openSettings("backups");
          }}
        >
          View backups
        </Button>
      </Buttons>
    </Corner>
  );
}
