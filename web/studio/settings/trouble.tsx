import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { version } from "../../../package.json";
import type {
  WireConnections,
  WireDisplays,
  WireLog,
  WirePackages,
  WireParts,
  WireStatus,
  WireValueList,
} from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { Segments } from "../../ui/segments.tsx";
import { inApp, openFolder, openTools } from "../frame/app.ts";
import { say } from "../frame/messages.tsx";
import { theLive } from "../live.ts";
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

interface Agent {
  getHighEntropyValues: (of: string[]) => Promise<{
    platform?: string;
    platformVersion?: string;
    fullVersionList?: { brand: string; version: string }[];
  }>;
}

/** Windows says 13 and more for Windows 11, and less for 10. */
async function system(): Promise<string[]> {
  const agent = (navigator as { userAgentData?: Agent }).userAgentData;
  const told = await agent?.getHighEntropyValues(["platformVersion", "fullVersionList"]).catch(() => undefined);
  const { platform = "Unknown system", platformVersion = "", fullVersionList = [] } = told ?? {};
  const windows = Number.parseInt(platformVersion, 10) >= 13 ? "Windows 11" : "Windows 10";
  const engine = fullVersionList.find(({ brand }) => brand === "Chromium")?.version;
  const name = platform === "Windows" ? windows : platform;
  return [`System: ${name}${platformVersion && ` (${platformVersion})`}`, `Web engine: ${engine ?? "unknown"}`];
}

/** Of these only how many there are, never which. */
async function summary(isDebug: boolean): Promise<string> {
  const [status, displays, parts, packages, connections, values, about] = await Promise.all([
    read<WireStatus>("/api/status"),
    read<WireDisplays>("/api/displays"),
    read<WireParts>("/api/parts"),
    read<WirePackages>("/api/packages"),
    read<WireConnections>("/api/connections"),
    read<WireValueList>("/api/values"),
    system(),
  ]);
  const live = theLive();
  const readers = [...new Set(values?.sources.flatMap(({ reader }) => reader ?? []))];
  const states = readers.map((reader) => live.state(reader));
  const mine = (all: { name: string }[] | undefined) => all?.filter(({ name }) => name.startsWith("mine/")).length;
  const count = (title: string, all: number | undefined, more = "") => `${title}: ${all ?? "not known"}${more}`;
  const on = displays?.displays.filter((one) => one.connections > 0).length;
  return [
    `Sidegrid: ${version}`,
    `Server: ${status?.version ?? "doesn't answer"}${status?.started ? `, since ${status.started}` : ""}`,
    ...about,
    count("Displays", displays?.displays.length, on === undefined ? "" : `, connected: ${on}`),
    count("Own screens", mine(parts?.screens)),
    count("Own widgets", mine(parts?.widgets)),
    count("Own themes", mine(parts?.themes)),
    count("Installed packages", packages?.packages.length),
    count("Connections", connections?.connections.length),
    `Data sources: ${states.filter((state) => state === "ok").length} answer, ${states.filter((state) => state === "stopped").length} don't`,
    `Data folder: ${status?.data?.state ?? "not known"}, put aside: ${status?.data?.aside.length ?? "not known"}`,
    `More in the log: ${isDebug ? "yes" : "no"}`,
  ].join("\n");
}

export function Summary({ row, isDebug }: Shown) {
  const [text, setText] = useState<string>();
  const [isStuck, setStuck] = useState(false);
  useEffect(() => {
    let isOver = false;
    const stop = onServer(() => void summary(isDebug).then((made) => isOver || setText(made)));
    return () => {
      isOver = true;
      stop();
    };
  }, [isDebug]);
  const copy = async () => {
    const made = await summary(isDebug);
    setText(made);
    try {
      await navigator.clipboard.writeText(made);
      setStuck(false);
      say("The summary is copied.");
    } catch {
      setStuck(true);
    }
  };
  return (
    <Part row={row}>
      <Buttons>
        <Button icon="copy" onClick={copy}>
          Copy
        </Button>
      </Buttons>
      {isStuck && <Note kind="alert">Windows doesn't let it be copied. Mark the text and press Ctrl+C.</Note>}
      {text && <Plain label="The summary" text={text} size="whole" />}
    </Part>
  );
}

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
