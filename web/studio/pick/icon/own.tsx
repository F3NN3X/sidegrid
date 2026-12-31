// The pictures in the user's library, as icons.
import { useEffect, useState } from "react";
import type { WireLibraryFile } from "../../../formats/types.ts";
import { Icon } from "../../../ui/icon.tsx";
import { readFiles, smallOf, useSmall } from "../picture/mine.ts";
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
    void readFiles().then((files) => {
      if (isOver) return;
      if (typeof files === "string") return setLibrary({ why: files });
      const of = (kind: string) => files.filter((one) => one.kind === kind && !one.problem);
      setLibrary({ files: [...of("icon"), ...of("picture")] });
    });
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
