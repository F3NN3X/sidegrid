import { type FormEvent, useId, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Text } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { offerFile } from "../../frame/open/offer.ts";
import { send } from "../../server.ts";
import type { Handling } from "./use-handling.ts";
import styles from "./ways.module.css";

/** The name of the part, and at its end the ways to install one that isn't from Themely. */
export function Ways({ title, handling: { file, busy, choose } }: { title: string; handling: Handling }) {
  const [isFolder, setFolder] = useState(false);
  const form = useId();

  const chooseFile = async () => {
    const chosen = file.current?.files?.[0];
    if (!chosen) return;
    await choose(() => offerFile(chosen));
    // The same file can be chosen again.
    if (file.current) file.current.value = "";
  };

  const chooseFolder = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const folder = String(new FormData(event.currentTarget).get("folder") ?? "");
    void choose(() => send("POST", "/api/package-folder", { folder }));
  };

  return (
    <div className={styles.head}>
      <h2>{title}</h2>
      <div className={styles.ways} data-help="own-packages/from-a-file-or-a-folder">
        <label className={styles.file} data-off={busy !== "" || undefined}>
          <Icon name="upload" />
          Install from a file
          <input ref={file} type="file" accept=".sidegrid" onChange={chooseFile} disabled={busy !== ""} />
        </label>
        <Button aria-expanded={isFolder} aria-controls={form} onClick={() => setFolder(!isFolder)}>
          From a folder
        </Button>
      </div>
      {isFolder && (
        <form
          id={form}
          className={styles.folder}
          data-help="own-packages/from-a-file-or-a-folder"
          onSubmit={chooseFolder}
        >
          <Text
            name="folder"
            aria-label="Folder of a package"
            placeholder="The folder of a package"
            required
            autoFocus
          />
          <Button type="submit" disabled={busy !== ""}>
            Look
          </Button>
        </form>
      )}
    </div>
  );
}
