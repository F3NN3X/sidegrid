import { useEffect, useState } from "react";
import type { WireLater, WireStatus } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import list from "../../ui/list.module.css";
import { ask, onServer } from "../server.ts";
import { openSettings } from "./app.ts";

const nameOf = (files: WireLater[]) => files.map(({ file, by }) => `${file} ${by}`).join();

/**
 * What a later version saved and this one can't read: which files, and the way back to what was there before the update. It is said
 * each time the studio opens, as long as it is so.
 */
export function LaterFiles() {
  const [files, setFiles] = useState<WireLater[]>([]);
  const [closed, setClosed] = useState("");
  useEffect(
    () =>
      onServer(async () => {
        const answer = await ask("/api/status").catch(() => undefined);
        if (answer?.ok) setFiles(((await answer.json()) as WireStatus).data?.later ?? []);
      }),
    [],
  );
  if (files.length === 0 || closed === nameOf(files)) return null;
  const close = () => setClosed(nameOf(files));
  const backups = () => {
    close();
    openSettings("backups");
  };
  return (
    <Dialog
      title="A newer version of Sidegrid saved these files"
      onClose={close}
      foot={
        <>
          <Button onClick={close}>Close</Button>
          <Button kind="main" onClick={backups}>
            View backups
          </Button>
        </>
      }
    >
      <p>These files are hidden because this version can't read them.</p>
      <ul className={list.told}>
        {files.map(({ file, by }) => (
          <li key={file}>
            <code data-copy>{file}</code>
            {by && `, saved by Sidegrid ${by}`}
          </li>
        ))}
      </ul>
      <p>
        They stay as they are, and nothing is written over them. Update Sidegrid to go on with them, or put back a
        backup from before the update.
      </p>
    </Dialog>
  );
}
