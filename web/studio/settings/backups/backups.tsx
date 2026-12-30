import { useEffect, useRef, useState } from "react";
import type { WireBackupFile } from "../../../formats/types.ts";
import { Ask } from "../../../ui/ask.tsx";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Rows, Row as Thing } from "../../../ui/rows.tsx";
import { useWhen } from "../../draw/when.ts";
import { say } from "../../frame/messages.tsx";
import { inWords } from "../../frame/save-as.ts";
import { useFailed } from "../../pick/backup/failed.ts";
import { FromFile } from "../../pick/backup/from-file.tsx";
import { make, NOT_SAVED, remove, saveElsewhere, useBackups } from "../../pick/backup/list.ts";
import { PutBack } from "../../pick/backup/put-back.tsx";
import { insideOf, WHY } from "../../pick/backup/words.ts";
import { Part } from "../part.tsx";
import type { Row } from "../rows.ts";

export function MakeBackup({ row }: { row: Row }) {
  const { doing } = useBackups();
  const [why, setWhy] = useState<string>();
  const go = async (without = false) => {
    setWhy(undefined);
    const wrong = await make(without);
    if (wrong) setWhy(wrong);
    else say("Backup created. It's first in the list.");
  };
  return (
    <Part row={row}>
      <Button disabled={doing !== undefined} onClick={() => go()}>
        {doing === "make" ? "One moment" : "Back up now"}
      </Button>
      {why === NOT_SAVED ? (
        <Note kind="alert">
          <p>{NOT_SAVED} No backup was made. Try again in a moment, or make one that doesn't have those changes.</p>
          <Button disabled={doing !== undefined} onClick={() => go(true)}>
            Back up without them
          </Button>
        </Note>
      ) : (
        why && <Note kind="alert">{why}</Note>
      )}
    </Part>
  );
}

export const BringBackup = ({ row }: { row: Row }) => (
  <Part row={row}>
    <FromFile onBrought={() => say("Backup imported. Restore it to apply changes.")}>Browse…</FromFile>
  </Part>
);

export function Backups({ row }: { row: Row }) {
  const { all, why } = useBackups();
  const failed = useFailed();
  const [chosen, setChosen] = useState<WireBackupFile>();
  return (
    <Part row={row}>
      {failed && <Note kind="alert">{failed.say}</Note>}
      {why && <Note kind="alert">{why}</Note>}
      {all?.backups.length === 0 && <p>No backups yet.</p>}
      {all && all.backups.length > 0 && (
        <Rows label={row.title}>
          {all.backups.map((backup) => (
            <One key={backup.name} backup={backup} onPutBack={() => setChosen(backup)} />
          ))}
        </Rows>
      )}
      {chosen?.inside && (
        <PutBack backup={chosen} inside={chosen.inside} now={all?.now} onClose={() => setChosen(undefined)} />
      )}
    </Part>
  );
}

function One({ backup, onPutBack }: { backup: WireBackupFile; onPutBack: () => void }) {
  const { doing, last } = useBackups();
  const [isAsking, setAsking] = useState(false);
  const [why, setWhy] = useState<string>();
  const byDelete = useRef<HTMLButtonElement>(null);
  const own = useRef<HTMLSpanElement>(null);
  const { inside, problem } = backup;
  const isLast = last === backup.name;
  const isBusy = doing !== undefined;
  const when = useWhen();
  const at = when(backup.made) ?? backup.made;
  // The one that was just made or brought here is seen, wherever the list was.
  useEffect(() => {
    if (isLast) own.current?.scrollIntoView({ block: "nearest" });
  }, [isLast]);
  const during = async (work: Promise<string | undefined>, done: string) => {
    setWhy(undefined);
    const wrong = await work;
    if (wrong) setWhy(wrong);
    else say(done);
  };
  const facts = [WHY[backup.why], inWords(backup.bytes), ...(inside ? [insideOf(inside)] : [])];
  return (
    <Thing
      title={at}
      tip={at}
      about={<span ref={own}>{facts.join(" · ")}</span>}
      actions={
        <>
          {inside && (
            <Button disabled={isBusy} aria-label={`Restore backup from ${at}`} onClick={onPutBack}>
              Restore…
            </Button>
          )}
          <Button
            kind="bare"
            icon="download"
            tip="Download copy"
            disabled={isBusy}
            onClick={() => during(saveElsewhere(backup), "Backup saved to Downloads.")}
          />
          <Button
            ref={byDelete}
            kind="bare"
            icon="trash"
            aria-label={`Delete backup from ${at}`}
            tip={isAsking ? undefined : "Delete"}
            disabled={isBusy}
            onClick={() => setAsking(true)}
          />
        </>
      }
    >
      {(problem || why || isAsking) && (
        <>
          {problem && <Note>{problem}</Note>}
          {why && <Note kind="alert">{why}</Note>}
          {isAsking && (
            <Ask
              by={byDelete}
              yes="Delete"
              busy={isBusy}
              onNo={() => setAsking(false)}
              onYes={() => during(remove(backup), "Backup deleted.").then(() => setAsking(false))}
            >
              <p>Permanently delete the backup from {at}?</p>
            </Ask>
          )}
        </>
      )}
    </Thing>
  );
}
