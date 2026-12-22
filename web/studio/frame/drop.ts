import { useEffect, useRef, useState } from "react";

type Taker = { take: (files: File[]) => void; tell: (isOver: boolean) => void };

/** Whoever wants files that are dropped: the last one that came is asked first. */
const takers: Taker[] = [];
/** Opens what is Sidegrid's own, wherever it is dropped, and all else that nobody else takes. */
let opener: Taker | undefined;

const isOurs = ({ name }: File) => /\.(sidegrid|json)$/i.test(name);
/** Something is being decided, and the page behind it waits. */
const isAsked = () => document.querySelector("dialog[open]") !== null;
const hasFiles = (event: DragEvent) => event.dataTransfer?.types.includes("Files") ?? false;
const first = () => takers.at(-1) ?? (isAsked() ? undefined : opener);

let shown: Taker | undefined;
function show(taker: Taker | undefined) {
  if (shown === taker) return;
  shown?.tell(false);
  shown = taker;
  taker?.tell(true);
}

function over(event: DragEvent) {
  if (!hasFiles(event)) return;
  event.preventDefault();
  const taker = first();
  if (event.dataTransfer) event.dataTransfer.dropEffect = taker ? "copy" : "none";
  show(taker);
}

// Out of the window it comes from nowhere. From one part of it to the next it doesn't.
const out = (event: DragEvent) => event.relatedTarget === null && show(undefined);

function drop(event: DragEvent) {
  if (!hasFiles(event)) return;
  event.preventDefault();
  show(undefined);
  const files = [...(event.dataTransfer?.files ?? [])];
  const taker = takers.at(-1);
  // Behind something that is being decided nothing is opened: that one says why it can't use it.
  const own = taker ? files.filter((file) => isAsked() || !opener || !isOurs(file)) : [];
  const rest = files.filter((file) => !own.includes(file));
  if (own.length > 0) taker?.take(own);
  if (rest.length > 0 && !isAsked()) opener?.take(rest);
}

window.addEventListener("dragover", over);
window.addEventListener("dragleave", out);
window.addEventListener("drop", drop);

/**
 * Files that are dropped anywhere in the window. Whether some are held over it now. `opens`: it is what opens Sidegrid's own files, for the
 * whole window.
 */
export function useDrop(onFiles: ((files: File[]) => void) | undefined, opens = false): boolean {
  const [isOver, setOver] = useState(false);
  const latest = useRef(onFiles);
  latest.current = onFiles;
  const isOn = onFiles !== undefined;
  useEffect(() => {
    if (!isOn) return;
    const own: Taker = { take: (files) => latest.current?.(files), tell: setOver };
    if (opens) opener = own;
    else takers.push(own);
    return () => {
      if (shown === own) show(undefined);
      if (opener === own) opener = undefined;
      const at = takers.indexOf(own);
      if (at >= 0) takers.splice(at, 1);
    };
  }, [isOn, opens]);
  return isOver;
}
