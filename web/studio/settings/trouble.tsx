import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { WireLog, WireStatus } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Segments } from "../../ui/segments.tsx";
import { inApp, openFolder, openTasks, openTools } from "../frame/app.ts";
import { ask, onServer } from "../server.ts";
import { Link, Part, Plain } from "./part.tsx";
import type { Row } from "./rows.ts";

interface Shown {
  row: Row;
  isDebug: boolean;
}

/** What the server says at this address. Undefined when it doesn't. */
async function read<T>(path: string): Promise<T | undefined> {
  const answer = await ask(path).catch(() => undefined);
  return answer?.ok ? ((await answer.json()) as T) : undefined;
}

const LOGS = [
  { value: "server", title: "Server" },
  { value: "app", title: "App" },
] as const;

export function Log({ row }: Shown) {
  const [which, setWhich] = useState<"server" | "app">("server");
  const [lines, setLines] = useState<string[] | "gone">();
  const box = useRef<HTMLElement>(null);
  const last = useRef(which);
  last.current = which;
  const look = useCallback(async () => {
    const log = await read<WireLog>(`/api/logs/${which}`);
    // The other one was chosen since.
    if (last.current === which) setLines(log?.lines ?? "gone");
  }, [which]);
  useEffect(() => onServer(look), [look]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the newest is seen each time there are others.
  useLayoutEffect(() => {
    box.current?.scrollTo(0, box.current.scrollHeight);
  }, [lines]);
  const text = lines === "gone" ? "The server doesn't answer." : lines?.join("\n") || "Nothing was written down yet.";
  return (
    <Part row={row}>
      <Buttons>
        <Segments label="Whose log" options={LOGS} value={which} onValue={setWhich} />
        <Button onClick={look}>Read again</Button>
        {inApp && <Button onClick={() => openFolder("logs")}>Show the folder</Button>}
      </Buttons>
      {lines && <Plain own={box} label="What is in the log" text={text} />}
    </Part>
  );
}

export function Tools({ row, isDebug }: Shown) {
  return (
    <Part row={row}>
      <Button disabled={!isDebug} onClick={openTools}>
        Open them
      </Button>
    </Part>
  );
}

export const Tasks = ({ row }: Shown) => (
  <Part row={row}>
    <Button onClick={openTasks}>Open it</Button>
  </Part>
);

export function DataFolder({ row }: Shown) {
  const [folder, setFolder] = useState<string>();
  useEffect(
    () => onServer(() => void read<WireStatus>("/api/status").then((status) => setFolder(status?.data?.folder))),
    [],
  );
  return (
    <Part row={row}>
      {folder && <code data-copy>{folder}</code>}
      {inApp && <Button onClick={() => openFolder("data")}>Show the folder</Button>}
    </Part>
  );
}

export const Fault = ({ row }: Shown) => (
  <Part row={row}>
    <Link to="https://github.com/F3NN3X/sidegrid/issues/new">Report it on GitHub</Link>
  </Part>
);
