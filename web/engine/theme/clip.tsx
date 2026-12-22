// The video behind a page. All of it is fetched before it plays, so it goes on when the server is gone, and it holds no connection.
import { type CSSProperties, useEffect, useRef, useState } from "react";
import { useSeen } from "../seen";
import type { Source } from "../source";

/** Milliseconds until it is asked for again when it didn't come, or when it stopped being one that plays. */
const AGAIN = 60_000;
const LESS = "(prefers-reduced-motion: reduce)";

function useLess(): boolean {
  const [isLess, setLess] = useState(() => matchMedia(LESS).matches);
  useEffect(() => {
    const asked = matchMedia(LESS);
    const turned = () => setLess(asked.matches);
    asked.addEventListener("change", turned);
    return () => asked.removeEventListener("change", turned);
  }, []);
  return isLess;
}

/** A name of a file that is a video. What an address or a value names is a picture. */
export const isClip = (name: string | undefined) => name !== undefined && /^(mine|files)\/.+\.(mp4|webm)$/i.test(name);

interface Given {
  name: string;
  source: Source;
  speed?: number;
  /** Only its first picture is shown. */
  isStill: boolean;
  style: CSSProperties;
}

/** It plays only while somebody can see it. One that isn't there, or can't be played, leaves its place empty. */
export function Clip({ name, source, speed = 1, isStill, style }: Given) {
  const node = useRef<HTMLVideoElement>(null);
  const [isSeen, isLess] = [useSeen(node), useLess()];
  useEffect(() => {
    const video = node.current as HTMLVideoElement;
    const stop = new AbortController();
    const { signal } = stop;
    let timer: ReturnType<typeof setTimeout>;
    let url = "";
    const letGo = () => {
      delete video.dataset.there;
      video.removeAttribute("src");
      video.load();
      URL.revokeObjectURL(url);
    };
    const load = async () => {
      const found = await source.video(name, signal).catch(() => undefined);
      if (signal.aborted) return;
      if (!found) {
        timer = setTimeout(load, AGAIN);
        return;
      }
      url = URL.createObjectURL(found);
      video.src = url;
    };
    const there = () => {
      video.dataset.there = "";
    };
    const broken = () => {
      // One that never played won't the next time either. The other can have lost what draws it, as when the PC slept.
      const hasPlayed = video.dataset.there !== undefined;
      letGo();
      if (hasPlayed) timer = setTimeout(load, AGAIN);
    };
    video.addEventListener("loadeddata", there, { signal });
    video.addEventListener("error", broken, { signal });
    void load();
    return () => {
      stop.abort();
      clearTimeout(timer);
      letGo();
    };
  }, [name, source]);
  const plays = isSeen && !isStill && !isLess;
  useEffect(() => {
    const video = node.current as HTMLVideoElement;
    const turn = () => {
      if (plays) video.play().catch(() => {});
      else video.pause();
    };
    turn();
    video.addEventListener("loadeddata", turn);
    return () => video.removeEventListener("loadeddata", turn);
  }, [plays]);
  useEffect(() => {
    // Whatever is loaded next begins with the first of the two.
    Object.assign(node.current as HTMLVideoElement, { defaultPlaybackRate: speed, playbackRate: speed });
  }, [speed]);
  return <video ref={node} muted loop playsInline disablePictureInPicture preload="auto" style={style} />;
}
