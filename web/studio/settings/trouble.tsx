import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { WireLog, WireStatus } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Segments } from "../../ui/segments.tsx";
import { inApp, openFolder, openTasks, openTools } from "../frame/app.ts";
import { useEvery } from "../frame/every.ts";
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

/** Milliseconds between two looks at the log. */
const EVERY = 2000;

/** Whether somebody reads further up in it, or has chosen some of it to copy: then it stays as it is. */
function isRead(box: HTMLElement): boolean {
  const { scrollHeight, scrollTop, clientHeight } = box;
  const chosen = getSelection();
  return (
    scrollHeight - scrollTop - clientHeight > 8 || (!!chosen && !chosen.isCollapsed && chosen.containsNode(box, true))
  );
}

/** The end of what was written down. New lines come by themselves for who is at its end. */
export function Log({ row }: Shown) {
  const [which, setWhich] = useState<"server" | "app">("server");
  const [lines, setLines] = useState<string[] | "gone">();
  const box = useRef<HTMLElement>(null);
  const last = useRef(which);
  last.current = which;
  /** Which of the two is shown now. */
  const shown = useRef<string>(undefined);
  const look = useCallback(async () => {
    const stays = () => shown.current === which && box.current !== null && isRead(box.current);
    if (stays()) return;
    const log = await read<WireLog>(`/api/logs/${which}`);
    // The other one was chosen since, or somebody began to read.
    if (last.current !== which || stays()) return;
    shown.current = which;
    const next = log?.lines ?? "gone";
    setLines((now) => (String(now) === String(next) ? now : next));
  }, [which]);
  useEvery(EVERY, look);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the newest is seen each time there are others.
  useLayoutEffect(() => {
    box.current?.scrollTo(0, box.current.scrollHeight);
  }, [lines]);
  const text =
    lines === "gone"
      ? "Server not responding. Check that Sidegrid is running."
      : lines?.join("\n") || "No log entries yet.";
  return (
    <Part row={row}>
      <Buttons>
        <Segments label="Log source" options={LOGS} value={which} onValue={setWhich} />
        {inApp && <Button onClick={() => openFolder("logs")}>Open folder</Button>}
      </Buttons>
      {lines && <Plain own={box} label="Log contents" text={text} />}
    </Part>
  );
}

export function Tools({ row, isDebug }: Shown) {
  return (
    <Part row={row}>
      <Button disabled={!isDebug} onClick={openTools}>
        Open tools
      </Button>
    </Part>
  );
}

export const Tasks = ({ row }: Shown) => (
  <Part row={row}>
    <Button onClick={openTasks}>Open Task Manager</Button>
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
      {inApp && <Button onClick={() => openFolder("data")}>Open folder</Button>}
    </Part>
  );
}

export const Fault = ({ row }: Shown) => (
  <Part row={row}>
    <Link to="https://github.com/F3NN3X/sidegrid/issues/new">Report it on GitHub</Link>
  </Part>
);
