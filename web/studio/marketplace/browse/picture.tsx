import { useLayoutEffect, useRef, useState } from "react";
import { file } from "../../../screen/source.ts";
import { Icon, type IconName } from "../../../ui/icon.tsx";
import { useBytes } from "../../draw/bytes.ts";
import { wait } from "../../draw/turns.ts";
import { ask } from "../../server.ts";
import styles from "./picture.module.css";

interface Props {
  /** Where it is on Themely. The server gets it from there. Left out: there is none. */
  address?: string;
  /** What stands there without it. */
  icon: IconName;
  /** cover: it fills its place. icon: a small square one. whole: as high as it is. */
  kind: "cover" | "icon" | "whole";
}

/** A picture of a package. It is fetched when it can be seen, and says nothing that isn't in words beside it. */
export function Picture({ address, icon, kind }: Props) {
  const box = useRef<HTMLSpanElement>(null);
  const [isMine, setMine] = useState(false);
  useLayoutEffect(() => wait(box.current as HTMLSpanElement, setMine), []);
  const [broken, setBroken] = useState<string>();
  const path = address && `/api/market-picture?${new URLSearchParams({ address })}`;
  const got = useBytes(isMine && path ? (stop) => file(ask, path, stop) : undefined, `${isMine} ${path}`);
  const isLost = !path || broken === path || got === null;
  return (
    <span
      ref={box}
      aria-hidden="true"
      data-kind={kind}
      data-lost={isLost || undefined}
      className={`${styles.picture} ${styles[kind]}`}
    >
      {isLost && <Icon name={icon} />}
      {!isLost && got && <img src={got.url} alt="" draggable={false} onError={() => setBroken(path)} />}
    </span>
  );
}
