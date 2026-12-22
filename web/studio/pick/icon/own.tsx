// The pictures in the user's library, as icons.
import { useEffect, useState } from "react";
import type { WireLibrary, WireLibraryFile } from "../../../formats/types.ts";
import { drawnWith } from "../../../screen/source.ts";
import { Icon } from "../../../ui/icon.tsx";
import { ask, whyNot } from "../../server.ts";
import styles from "./icon.module.css";

/** A few at a time, so the window has a connection left for the rest. */
const { file: fetched } = drawnWith(ask, "");

interface Library {
  files?: WireLibraryFile[];
  why?: string;
}

/** What can be an icon, those that were made as one first. It is asked for once, when `isAsked`. */
export function useOwnIcons(isAsked: boolean): Library {
  const [library, setLibrary] = useState<Library>({});
  useEffect(() => {
    if (!isAsked) return;
    let isOver = false;
    const read = async (): Promise<Library> => {
      const answer = await ask("/api/library");
      if (!answer.ok) return { why: await whyNot(answer) };
      const { files } = (await answer.json()) as WireLibrary;
      const of = (kind: string) => files.filter((one) => one.kind === kind && !one.problem);
      return { files: [...of("icon"), ...of("picture")] };
    };
    read()
      .catch(() => ({ why: "The server doesn't answer." }))
      .then((found) => !isOver && setLibrary(found));
    return () => {
      isOver = true;
    };
  }, [isAsked]);
  return library;
}

/** A picture of the library's, small. Until it is there, and when it can't be read, the sign for a picture stands there. */
export function OwnIcon({ name }: { name: string }) {
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    const stop = new AbortController();
    let made: string | undefined;
    // The server makes a picture small, and what is drawn with lines is.
    fetched(/\.svg$/i.test(name) ? `mine/${name}` : `mine/${name}/small`, stop.signal)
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
  }, [name]);
  if (!url) return <Icon name="image" />;
  return <img className={styles.own} src={url} alt="" draggable={false} onError={() => setUrl(undefined)} />;
}
