// The pictures and videos in the user's library, and what is added to it from here.
import { useCallback, useEffect, useState } from "react";
import type { WireAddedFile, WireLibrary, WireLibraryFile } from "../../../formats/types.ts";
import { drawnWith } from "../../../screen/source.ts";
import { useBytes } from "../../draw/bytes.ts";
import { ask, NOT_THERE, whyNot } from "../../server.ts";

/** A few at a time, so the window has a connection left for the rest. */
const { file: fetched } = drawnWith(ask, "");
/** The most the server takes. Of one that is larger it only says so when all of it was sent. */
export const LARGEST = 70 * 1024 * 1024;

/** All files of the library, or why nobody can say. */
export async function readFiles(): Promise<WireLibraryFile[] | string> {
  try {
    const answer = await ask("/api/library");
    return answer.ok ? ((await answer.json()) as WireLibrary).files : await whyNot(answer);
  } catch {
    return NOT_THERE;
  }
}

export interface Mine {
  files?: WireLibraryFile[];
  why?: string;
}

/** What can be shown from the library, the newest first. `again` reads it once more. */
export function useMine(hasVideos: boolean): Mine & { again: () => Promise<void> } {
  const [mine, setMine] = useState<Mine>({});
  const again = useCallback(async () => {
    const files = await readFiles();
    if (typeof files === "string") return setMine({ why: files });
    const kinds = ["picture", "icon", ...(hasVideos ? ["video"] : [])];
    const own = files.filter(({ kind, problem }) => kinds.includes(kind) && !problem);
    setMine({ files: own.sort((a, b) => (b.changed ?? "").localeCompare(a.changed ?? "")) });
  }, [hasVideos]);
  useEffect(() => void again(), [again]);
  return { ...mine, again };
}

/**
 * Puts a file in the library, no larger than it has to be to fill this. What it is called there, or why it isn't. `unread`: what is said
 * of a folder.
 */
export async function add(
  file: File,
  fills: { width: number; height: number },
  unread = "Couldn't upload. Choose a file instead of a folder.",
): Promise<WireAddedFile | string> {
  if (file.size > LARGEST) return "It is larger than 70 MB.";
  const query = new URLSearchParams({ name: file.name, fills: `${fills.width}x${fills.height}` });
  try {
    const answer = await ask(`/api/library?${query}`, { method: "POST", body: file });
    return answer.ok ? ((await answer.json()) as WireAddedFile) : await whyNot(answer);
  } catch {
    return unread;
  }
}

/** An address in this page for a small picture, once it is there. `path` is undefined as long as nobody wants it. */
export const useSmall = (path: string | undefined): string | undefined =>
  useBytes(path ? (stop) => fetched(path, stop) : undefined, path ?? "")?.url;

/** Where the small one of a file is. The server makes a picture small, and what is drawn with lines is. */
export const smallOf = (name: string) => (/\.svg$/i.test(name) ? `mine/${name}` : `mine/${name}/small`);
