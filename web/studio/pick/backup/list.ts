// The backups there are, for the three rows that are about them, and what the server is told to do with one.
import { useEffect, useSyncExternalStore } from "react";
import type { WireBackup, WireBackupFile, WireBackups, WireError } from "../../../formats/types.ts";
import { files } from "../../files/use.ts";
import { settingsChanged } from "../../frame/app.ts";
import { saveAs } from "../../frame/save-as.ts";
import { ask, onServer, send, whyNot } from "../../server.ts";

interface State {
  /** Undefined until the server says. */
  all?: WireBackups;
  /** Why they can't be listed. */
  why?: string;
  /** What is being done. One thing at a time. */
  doing?: "make" | "bring" | "restore" | "delete" | "save";
  /** The one that came last, by the user. */
  last?: string;
}

export const GONE = "Server not responding. Check that Sidegrid is running.";
/** More than that no backup is (LIMITS in store/backup.rs). */
const LARGEST = 4_000_000_000;

let state: State = {};
const listeners = new Set<() => void>();
const put = (more: Partial<State>) => {
  state = { ...state, ...more };
  for (const call of listeners) call();
};
const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};

async function read() {
  try {
    const answer = await ask("/api/backups");
    if (answer.ok) put({ all: (await answer.json()) as WireBackups, why: undefined });
    else put({ why: await whyNot(answer) });
  } catch {
    put({ why: GONE });
  }
}

export function useBackups(): State {
  useEffect(() => onServer(read), []);
  return useSyncExternalStore(listen, () => state);
}

/** Does one thing, and gives why it wasn't done. */
async function during(doing: NonNullable<State["doing"]>, work: () => Promise<string | undefined>) {
  if (state.doing) return "Another operation is in progress. Wait and try again.";
  put({ doing });
  const why = await work().catch(() => GONE);
  put({ doing: undefined });
  await read();
  return why;
}

const isNew = async (answer: Response) => {
  if (!answer.ok) return whyNot(answer);
  put({ last: ((await answer.json()) as WireBackup).name });
  return undefined;
};

/** Why neither is done: what this window has isn't saved. Whoever asks can go on without it. */
export const NOT_SAVED = "Your latest changes aren't saved yet.";

/** What this window hasn't saved goes in it too. `without`: the user said that it needn't. */
export const make = (without = false) =>
  during("make", async () => {
    if (!(await files.flush()) && !without) return NOT_SAVED;
    return isNew(await ask("/api/backups", { method: "POST" }));
  });

/** From a file. The server looks at all of it, and nothing is put back. */
export const bring = (file: File) =>
  during("bring", async () => {
    if (file.size > LARGEST) return "Backup exceeds the 4 GB limit. Choose a smaller file.";
    return isNew(await ask("/api/backup-file", { method: "POST", body: file }));
  });

const pathOf = ({ name }: WireBackupFile) => `/api/backups/${encodeURIComponent(name)}`;

export const remove = (backup: WireBackupFile) =>
  during("delete", async () => {
    const answer = await ask(pathOf(backup), { method: "DELETE" });
    // Somebody was faster.
    return answer.ok || answer.status === 404 ? undefined : whyNot(answer);
  });

export const saveElsewhere = (backup: WireBackupFile) =>
  during("save", async () => {
    const answer = await ask(pathOf(backup));
    if (!answer.ok) return whyNot(answer);
    saveAs(`sidegrid-backup-${backup.name}.zip`, await answer.blob());
    return undefined;
  });

const UNKNOWN = "Server disconnected during restore. Check your screens and backups before retrying.";

/** The user has seen what is in it and what isn't. `without`: also that what isn't saved is lost. */
export const restore = (backup: WireBackupFile, without = false) =>
  during("restore", async () => {
    if (!(await files.flush()) && !without) return NOT_SAVED;
    const answer = await send("POST", `${pathOf(backup)}/restore`, { accept: true }).catch(() => undefined);
    if (!answer) return UNKNOWN;
    if (!answer.ok) {
      const { error } = (await answer.json()) as WireError;
      // It is back, and only the displays wait.
      if (error.code !== "late") return error.say;
    }
    files.restored();
    settingsChanged();
    return undefined;
  });
