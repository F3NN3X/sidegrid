// The pictures in the user's library, as icons.
import { useEffect, useState } from "react";
import type { WireLibrary, WireLibraryFile } from "../../../formats/types.ts";
import { Icon } from "../../../ui/icon.tsx";
import { ask, whyNot } from "../../server.ts";
import { smallOf, useSmall } from "../picture/mine.ts";
import styles from "./icon.module.css";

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
      .catch(() => ({ why: "Server not responding. Check that Sidegrid is running." }))
      .then((found) => !isOver && setLibrary(found));
    return () => {
      isOver = true;
    };
  }, [isAsked]);
  return library;
}

/** A picture of the library's, small. Until it is there, and when it can't be read, the sign for a picture stands there. */
export function OwnIcon({ name }: { name: string }) {
  const url = useSmall(smallOf(name));
  const [broken, setBroken] = useState<string>();
  if (!url || url === broken) return <Icon name="image" />;
  return <img className={styles.own} src={url} alt="" draggable={false} onError={() => setBroken(url)} />;
}
