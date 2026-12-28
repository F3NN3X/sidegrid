// What was thrown away in this window, so it can be taken back as long as the window is open. The server keeps it for 30 days.
import type { WireError } from "../../formats/types.ts";
import { ask, whyNot } from "../server.ts";
import { type File, fileOf, library, pathOf, readAgain } from "./files.ts";
import { held } from "./kept.ts";

interface Gone {
  name: string;
  version: string;
}

/** Those that went in one go. */
interface Batch {
  id: number;
  files: Gone[];
  /** Why some of them didn't come back. */
  why?: string;
}

const deleted = held<Batch[]>([]);
export const useDeleted = deleted.use;
let ids = 0;

const from = (version: string) => ({ headers: { "If-Match": `"${version}"` } });

export interface Went {
  /** Something else uses these by now, or they changed: nobody was told of that. */
  again: string[];
  /** Why others weren't deleted. */
  why?: string;
}

/** Throws these away. What the user was told of each is said with it, so one that is used in another place by now stays. */
export async function remove(files: File[]): Promise<Went> {
  const gone: Gone[] = [];
  const went: Went = { again: [] };
  for (const { name, version, told } of files) {
    if (!version) continue;
    try {
      const query = told ? `?${new URLSearchParams({ told })}` : "";
      const answer = await ask(pathOf(name, query), { method: "DELETE", ...from(version) });
      if (answer.ok) gone.push({ name, version });
      else if (answer.status !== 404) {
        const { code, say } = ((await answer.json()) as WireError).error;
        if (code === "used" || code === "stale") went.again.push(name);
        else went.why = `Couldn't delete ${name}. ${say}`;
      }
    } catch {
      went.why = "Server not responding. Check which files remain before retrying.";
      break;
    }
  }
  if (gone.length > 0) deleted.set([...deleted.get(), { id: ++ids, files: gone }]);
  await readAgain();
  return went;
}

/** Has them back where they were. Those that can't come stay in the list, with why. */
export async function takeBack({ id, files }: Batch) {
  const stays: Gone[] = [];
  let why: string | undefined;
  for (const file of files) {
    try {
      const answer = await ask(pathOf(file.name, "/back"), { method: "POST", ...from(file.version) });
      if (answer.ok) continue;
      // Another window had it back.
      if (answer.status === 404 && fileOf(file.name)) continue;
      why = answer.status === 404 ? "File no longer in the trash. Undo unavailable." : await whyNot(answer);
    } catch {
      why = "Server not responding. Check that Sidegrid is running.";
    }
    stays.push(file);
  }
  deleted.set(
    deleted.get().flatMap((batch) => (batch.id !== id ? [batch] : stays.length > 0 ? [{ id, files: stays, why }] : [])),
  );
  await readAgain();
}

/** These are there again, because they were added again or came with a backup: there is nothing to take back any more. */
function areBack(isThere: (name: string) => boolean) {
  const before = deleted.get();
  if (!before.some(({ files }) => files.some(({ name }) => isThere(name)))) return;
  const left = before.map((batch) => ({ ...batch, files: batch.files.filter(({ name }) => !isThere(name)) }));
  deleted.set(left.filter(({ files }) => files.length > 0));
}
export const isBack = (name: string) => areBack((one) => one === name);
library.listen(() => {
  // The list from before can still have what went just now.
  if (library.get().why === undefined) areBack((name) => fileOf(name) !== undefined);
});

export const forget = (id: number) => deleted.set(deleted.get().filter((batch) => batch.id !== id));
