import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { drawnWith } from "../../screen/source.ts";
import { Icon, type IconName } from "../../ui/icon.tsx";
import { wait } from "../draw/turns.ts";
import { idOf } from "../pick/font/mine.ts";
import { lettersOf, Sample } from "../pick/font/sample.tsx";
import { ask } from "../server.ts";
import { type File, pathOf } from "./files.ts";
import styles from "./picture.module.css";
import { KINDS } from "./words.ts";

/** A few at a time, so the window has a connection left for the rest. */
const { file: fetched } = drawnWith(ask, "");

export const ICONS: Record<File["kind"], IconName> = {
  picture: "image",
  icon: "shapes",
  video: "film",
  font: "font",
  other: "alert",
};

/** The bytes, with an address in this page for them. Undefined: not there yet. None: there is nothing to show. */
function useBytes(read: ((stop: AbortSignal) => Promise<Blob | undefined>) | undefined, of: string) {
  const [got, setGot] = useState<{ url: string } | null>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `of` says what is read.
  useEffect(() => {
    setGot(undefined);
    if (!read) return;
    const stop = new AbortController();
    let made: string | undefined;
    read(stop.signal)
      .catch(() => undefined)
      .then((bytes) => {
        if (stop.signal.aborted) return;
        made = bytes && URL.createObjectURL(bytes);
        setGot(made ? { url: made } : null);
      });
    return () => {
      stop.abort();
      if (made) URL.revokeObjectURL(made);
    };
  }, [of]);
  return got;
}

/** How a file looks, small. It is fetched when it can be seen, and let go when it is long out of sight. */
export function Preview({ file: { name, kind, version, problem } }: { file: File }) {
  const box = useRef<HTMLSpanElement>(null);
  const [isMine, setMine] = useState(false);
  useLayoutEffect(() => wait(box.current as HTMLSpanElement, setMine), []);
  const [isBroken, setBroken] = useState(false);
  const isFont = kind === "font" && !problem;
  const isShown = !problem && (kind === "picture" || kind === "icon");
  // A picture is made small by the server. The others are small, or can't be made so.
  const path = kind === "picture" ? `mine/${name}/small` : `mine/${name}`;
  const got = useBytes(isMine && isShown ? (stop) => fetched(path, stop) : undefined, `${isMine} ${version} ${path}`);
  const isLost = isBroken || got === null;
  return (
    <span
      ref={box}
      role="img"
      aria-label={isLost ? `${KINDS[kind]}, it can't be read` : KINDS[kind]}
      className={`${styles.preview} ${styles[kind]}`}
    >
      {isFont ? (
        <Sample of={lettersOf(idOf(name))}>Ag 123</Sample>
      ) : !isShown || isLost ? (
        <Icon name={problem || isLost ? "alert" : ICONS[kind]} />
      ) : (
        got && <img src={got.url} alt="" draggable={false} onError={() => setBroken(true)} />
      )}
      {isLost && <small>It can't be read</small>}
    </span>
  );
}

/** A video that can be played, for the one that is chosen. */
export function Player({ file: { name, version } }: { file: File }) {
  const [isBroken, setBroken] = useState(false);
  const read = async (signal: AbortSignal) => {
    const answer = await ask(pathOf(name), { signal });
    return answer.ok ? answer.blob() : undefined;
  };
  const got = useBytes(read, `${version} ${name}`);
  if (isBroken || got === null)
    return <p>This video can't be played here. It may be made in a way Sidegrid doesn't know.</p>;
  return got && <video className={styles.player} src={got.url} controls muted loop onError={() => setBroken(true)} />;
}
