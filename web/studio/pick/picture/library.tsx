import { type KeyboardEvent, useLayoutEffect, useRef, useState } from "react";
import type { WireLibraryFile } from "../../../formats/types.ts";
import { Text } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { wait } from "../../draw/turns.ts";
import { type Mine, smallOf, useSmall } from "./mine.ts";
import styles from "./picture.module.css";

/** A file of the library, small. It is fetched when it can be seen. */
function Tile({ file: { name, kind } }: { file: WireLibraryFile }) {
  const box = useRef<HTMLSpanElement>(null);
  const [isMine, setMine] = useState(false);
  useLayoutEffect(() => wait(box.current as HTMLSpanElement, setMine), []);
  const url = useSmall(isMine && kind !== "video" ? smallOf(name) : undefined);
  return (
    <span ref={box} className={kind === "icon" ? styles.lines : undefined}>
      {url ? <img src={url} alt="" draggable={false} /> : <Icon name={kind === "video" ? "film" : "image"} />}
    </span>
  );
}

interface Props extends Mine {
  /** The name of the one that is chosen, without `mine/`. */
  chosen?: string;
  onChoose: (name: string) => void;
}

/** What the library has to show. Tab leads to one of them, and the arrows go on from there. */
export function MineList({ files, why, chosen, onChoose }: Props) {
  const [asked, ask] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const found = files?.filter(({ name }) => name.toLowerCase().includes(asked.trim().toLowerCase())) ?? [];
  const first = found.some(({ name }) => name === chosen) ? chosen : found[0]?.name;
  const onKeyDown = (event: KeyboardEvent) => {
    const all = [...(list.current?.querySelectorAll<HTMLElement>("button") ?? [])];
    const now = all.indexOf(event.target as HTMLElement);
    const second = all.findIndex((one) => one.offsetTop !== all[0]?.offsetTop);
    const wide = second < 0 ? all.length : second;
    const by = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: wide, ArrowUp: -wide }[event.key];
    if (by === undefined) return;
    event.preventDefault();
    const next = all[now + by];
    next?.focus();
    next?.click();
  };
  if (why) return <p role="alert">{why}</p>;
  if (!files) return <p>One moment.</p>;
  if (files.length === 0) return <p>Your library has nothing to show yet. Add something from this PC.</p>;
  return (
    <>
      <Text
        type="search"
        aria-label="Search the library"
        placeholder="Search"
        value={asked}
        onChange={({ target }) => ask(target.value)}
      />
      {found.length === 0 && <p>Nothing is called this.</p>}
      <div ref={list} className={styles.tiles} role="radiogroup" aria-label="Your library" onKeyDown={onKeyDown}>
        {found.map((file) => (
          // biome-ignore lint/a11y/useSemanticElements: a radio button of the browser can't have a picture in it.
          <button
            key={file.name}
            type="button"
            role="radio"
            aria-checked={file.name === chosen}
            tabIndex={file.name === first ? 0 : -1}
            onClick={() => onChoose(file.name)}
          >
            <Tile file={file} />
            <small>{file.name}</small>
          </button>
        ))}
      </div>
    </>
  );
}
