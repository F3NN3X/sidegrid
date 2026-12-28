// The pictures and videos in the user's library, and what is added to it from here.
import { useCallback, useEffect, useState } from "react";
import type { WireAddedFile, WireLibrary, WireLibraryFile } from "../../../formats/types.ts";
import { drawnWith } from "../../../screen/source.ts";
import { ask, whyNot } from "../../server.ts";

/** A few at a time, so the window has a connection left for the rest. */
const { file: fetched } = drawnWith(ask, "");
export const GONE = "Server not responding. Check that Sidegrid is running.";
/** The most the server takes. Of one that is larger it only says so when all of it was sent. */
const LARGEST = 70 * 1024 * 1024;

export interface Mine {
  files?: WireLibraryFile[];
  why?: string;
}

/** What can be shown from the library, the newest first. `again` reads it once more. */
export function useMine(hasVideos: boolean): Mine & { again: () => Promise<void> } {
  const [mine, setMine] = useState<Mine>({});
  const again = useCallback(async () => {
    try {
      const answer = await ask("/api/library");
      if (!answer.ok) return setMine({ why: await whyNot(answer) });
      const { files } = (await answer.json()) as WireLibrary;
      const kinds = ["picture", "icon", ...(hasVideos ? ["video"] : [])];
      const own = files.filter(({ kind, problem }) => kinds.includes(kind) && !problem);
      setMine({ files: own.sort((a, b) => (b.changed ?? "").localeCompare(a.changed ?? "")) });
    } catch {
      setMine({ why: GONE });
    }
  }, [hasVideos]);
  useEffect(() => void again(), [again]);
  return { ...mine, again };
}

/** Puts a file in the library, no larger than it has to be to fill this. What it is called there, or why it isn't. */
export async function add(file: File, fills: { width: number; height: number }): Promise<{ name: string } | string> {
  if (file.size > LARGEST) return "It is larger than 70 MB.";
  const query = new URLSearchParams({ name: file.name, fills: `${fills.width}x${fills.height}` });
  try {
    const answer = await ask(`/api/library?${query}`, { method: "POST", body: file });
    return answer.ok ? ((await answer.json()) as WireAddedFile) : await whyNot(answer);
  } catch {
    return "Couldn't upload. Choose a file instead of a folder.";
  }
}

/** An address in this page for a small picture, once it is there. `path` is undefined as long as nobody wants it. */
export function useSmall(path: string | undefined): string | undefined {
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    if (!path) return;
    const stop = new AbortController();
    let made: string | undefined;
    fetched(path, stop.signal)
      .catch(() => undefined)
      .then((bytes) => {
        if (stop.signal.aborted || !bytes) return;
        made = URL.createObjectURL(bytes);
        setUrl(made);
      });
    return () => {
      stop.abort();
      setUrl(undefined);
      if (made) URL.revokeObjectURL(made);
    };
  }, [path]);
  return url;
}

/** Where the small one of a file is. The server makes a picture small, and what is drawn with lines is. */
export const smallOf = (name: string) => (/\.svg$/i.test(name) ? `mine/${name}` : `mine/${name}/small`);
