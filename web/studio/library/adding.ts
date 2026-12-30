// Files on their way into the library, one after the other. They go on when the user goes to another section.
import type { WireAddedFile } from "../../formats/types.ts";
import { ask, whyNot } from "../server.ts";
import { isBack } from "./deleted.ts";
import { readAgain } from "./files.ts";
import { held } from "./kept.ts";

/** Such as 1920 by 550: a picture is made no larger than it has to be to fill this. */
export interface Size {
  width: number;
  height: number;
}

interface Adding {
  /** So many are still to be sent. */
  left: number;
  /** So many there were in all, since there was nothing to do. */
  all: number;
  /** What wasn't added, and why. */
  failed: { id: number; name: string; why: string }[];
  /** What the last ones are called in the library. */
  added: string[];
  /** Of those, so many were there already. */
  had: number;
}

const NOTHING: Adding = { left: 0, all: 0, failed: [], added: [], had: 0 };
const adding = held(NOTHING);
export const useAdding = adding.use;
export const forgetFailed = () => adding.set({ ...adding.get(), failed: [] });

/** The most the server takes. Of one that is larger it only says so when all of it was sent. */
const LARGEST = 70 * 1024 * 1024;
interface Waiting {
  file: Blob & { name: string };
  fills: Size;
  /** Called with what it is called in the library, or with nothing when it wasn't added. */
  done: (name?: string) => void;
}
const waiting: Waiting[] = [];
let ids = 0;

async function send({ file, fills }: Waiting): Promise<WireAddedFile | string> {
  if (file.size > LARGEST) return "It is larger than 70 MB.";
  const query = new URLSearchParams({ name: file.name, fills: `${fills.width}x${fills.height}` });
  try {
    const answer = await ask(`/api/library?${query}`, { method: "POST", body: file });
    return answer.ok ? ((await answer.json()) as WireAddedFile) : await whyNot(answer);
  } catch {
    return "Couldn't add the file. For a folder, add the files inside it.";
  }
}

/** Adds these. Once all of them are done it says what those that were added are called, also the ones that were there already. */
export async function add(files: Iterable<File>, fills: Size): Promise<string[]> {
  const more: Waiting[] = [];
  const names = [...files].map((file) => new Promise<string | undefined>((done) => more.push({ file, fills, done })));
  if (more.length === 0) return [];
  const isBusy = adding.get().left > 0;
  const before = isBusy ? adding.get() : NOTHING;
  adding.set({ ...before, left: before.left + more.length, all: before.all + more.length });
  waiting.push(...more);
  if (!isBusy) void sendAll();
  return [...new Set((await Promise.all(names)).filter((name) => name !== undefined))];
}

async function sendAll() {
  for (let one = waiting.shift(); one; one = waiting.shift()) {
    const done = await send(one);
    if (typeof done !== "string") {
      isBack(done.name);
      await readAgain();
    }
    // Others can have come while that was read.
    const now = adding.get();
    const next = { ...now, left: now.left - 1 };
    if (typeof done === "string") next.failed = [...now.failed, { id: ++ids, name: one.file.name, why: done }];
    else {
      next.added = [...now.added.filter((name) => name !== done.name), done.name];
      next.had += done.had ? 1 : 0;
    }
    adding.set(next);
    one.done(typeof done === "string" ? undefined : done.name);
  }
}
