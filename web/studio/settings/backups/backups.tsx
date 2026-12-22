import { useEffect, useRef, useState } from "react";
import type { WireBackupFile } from "../../../formats/types.ts";
import { Ask } from "../../../ui/ask.tsx";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Rows, Row as Thing } from "../../../ui/rows.tsx";
import { say } from "../../frame/messages.tsx";
import { inWords } from "../../frame/save-as.ts";
import { Part } from "../part.tsx";
import type { Row } from "../rows.ts";
import { bring, make, remove, saveElsewhere, useBackups } from "./list.ts";
import { PutBack } from "./put-back.tsx";
import { insideOf, madeAt, WHY } from "./words.ts";

export function MakeBackup({ row }: { row: Row }) {
  const { doing } = useBackups();
  const [why, setWhy] = useState<string>();
  const go = async () => {
    setWhy(undefined);
    const wrong = await make();
    if (wrong) setWhy(wrong);
    else say("The backup is made. It is the first in the list.");
  };
  return (
    <Part row={row}>
      <Button disabled={doing !== undefined} onClick={go}>
        {doing === "make" ? "One moment" : "Make one now"}
      </Button>
      {why && <Note kind="alert">{why}</Note>}
    </Part>
  );
}

export function BringBackup({ row }: { row: Row }) {
  const { doing } = useBackups();
  const [why, setWhy] = useState<string>();
  const field = useRef<HTMLInputElement>(null);
  const take = async (file: File) => {
    setWhy(undefined);
    const wrong = await bring(file);
    if (wrong) setWhy(wrong);
    else say("The backup is in the list. Nothing else is changed yet.");
  };
  return (
    <Part row={row}>
      <Button icon="upload" disabled={doing !== undefined} onClick={() => field.current?.click()}>
        {doing === "bring" ? "One moment" : "Choose a file"}
      </Button>
      <input
        ref={field}
        type="file"
        accept=".zip"
        hidden
        aria-label="The file of a backup"
        onChange={({ target }) => {
          const file = target.files?.[0];
          // The same one can be chosen again.
          target.value = "";
          if (file) void take(file);
        }}
      />
      {why && <Note kind="alert">{why}</Note>}
    </Part>
  );
}

export function Backups({ row }: { row: Row }) {
  const { all, why } = useBackups();
  const [chosen, setChosen] = useState<WireBackupFile>();
  return (
    <Part row={row}>
      {why && <Note kind="alert">{why}</Note>}
      {all?.backups.length === 0 && <p>There is none yet.</p>}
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
  const at = madeAt(backup);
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
            <Button disabled={isBusy} aria-label={`Put back the backup of ${at}`} onClick={onPutBack}>
              Put back
            </Button>
          )}
          <Button
            kind="bare"
            icon="download"
            tip="Save it elsewhere"
            disabled={isBusy}
            onClick={() => during(saveElsewhere(backup), "The backup is saved, with your downloads.")}
          />
          <Button
            ref={byDelete}
            kind="bare"
            icon="trash"
            aria-label="Delete"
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
              onYes={() => during(remove(backup), "The backup is deleted.").then(() => setAsking(false))}
            >
              <p>Delete the backup of {at}? It is gone for good then.</p>
            </Ask>
          )}
        </>
      )}
    </Thing>
  );
}
