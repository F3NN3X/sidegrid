import { useRef, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { bring, useBackups } from "./list.ts";

interface Props {
  /** It is among the backups now, as the last one. */
  onBrought: () => void;
  children: string;
}

/** Takes in a backup from a file. Nothing is put back by that. */
export function FromFile({ onBrought, children }: Props) {
  const { doing } = useBackups();
  const [why, setWhy] = useState<string>();
  const field = useRef<HTMLInputElement>(null);
  const take = async (file: File) => {
    setWhy(undefined);
    const wrong = await bring(file);
    if (wrong) setWhy(wrong);
    else onBrought();
  };
  return (
    <>
      <Button icon="upload" disabled={doing !== undefined} onClick={() => field.current?.click()}>
        {doing === "bring" ? "One moment" : children}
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
    </>
  );
}
