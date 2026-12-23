import { useEffect, useMemo, useRef, useState } from "react";
import type { Video } from "../../../formats/types";
import { useRead } from "../../read";
import type { Scope } from "../../scope";
import { useSeen } from "../../seen";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";
import { shows } from "../image/image";
import { Line } from "../text/text";
import { play } from "./play";

const NOTHING = "There is nothing to see here now.";

/** A clip or a stream that a value names. It plays only while somebody can see it. */
export function VideoElement({ spec, scope }: { spec: Video; scope: Scope }) {
  const { video, still, sound, fit = "contain" } = spec;
  const node = useRef<HTMLDivElement>(null);
  const isSeen = useSeen(node);
  const readName = useMemo(() => {
    const read = scope.raw(video);
    return (look: Look) => {
      const { value } = read(look);
      return typeof value === "string" && value !== "" ? value : undefined;
    };
  }, [scope, video]);
  const name = useRead(scope, readName);
  const [isThere, setThere] = useState<boolean>();
  const hasSound = useRef(false);
  const { source } = scope;
  useEffect(() => {
    if (!isSeen || !name || !node.current) return;
    const stop = new AbortController();
    hasSound.current = false;
    void play(name, source, node.current, setThere, () => hasSound.current, stop.signal);
    return () => {
      stop.abort();
      setThere(undefined);
    };
  }, [isSeen, name, source]);
  const start = useMemo(
    () => (picture: HTMLImageElement | null) => {
      if (!picture || still === undefined) return undefined;
      const read = scope.raw(still);
      const shown = shows(picture, scope.source, () => {});
      const stop = scope.add((look: Look) => {
        const { value } = read(look);
        shown.show(typeof value === "string" ? value : undefined);
      });
      return () => {
        stop();
        shown.end();
      };
    },
    [scope, still],
  );
  const turn = () => {
    hasSound.current = !hasSound.current;
    const clip = node.current?.querySelector("video");
    if (clip) clip.muted = !hasSound.current;
    if (node.current) mark(node.current, "aria-pressed", String(hasSound.current));
  };
  const touched = sound && {
    role: "button",
    tabIndex: 0,
    "aria-label": "Sound",
    "aria-pressed": false,
    onClick: turn,
    onKeyDown: ({ key }: { key: string }) => {
      if (key === "Enter" || key === " ") turn();
    },
  };
  return (
    <div
      className="video"
      {...common(spec)}
      data-fit={fit}
      data-wanted={(isSeen && name) || undefined}
      data-there={isThere ? "" : undefined}
      ref={node}
      {...touched}
    >
      {still !== undefined && <img className="still" alt="" draggable={false} ref={start} />}
      {(!name || isThere === false) && (
        <div className="said">
          <Line part="label" template={NOTHING} align="center" lines={3} scope={scope} />
        </div>
      )}
    </div>
  );
}
