import { useState } from "react";
import { Button, Buttons } from "../../ui/button.tsx";
import { useFailed } from "../pick/backup/failed.ts";
import { openSettings } from "./app.ts";
import { Corner } from "./update/card.tsx";

/** A backup on a schedule that wasn't made: nobody was there to see it. */
export function FailedBackup() {
  const why = useFailed();
  const [closed, setClosed] = useState<string>();
  if (!why || closed === why) return null;
  const close = () => setClosed(why);
  return (
    <Corner label="Scheduled backup">
      <p>
        <b>Scheduled backup failed.</b> {why}
      </p>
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
