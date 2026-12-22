// A line that says how something is done. It goes for good when it is closed, or once the user has done what it says. This window's
// storage holds which are gone.
import { useSyncExternalStore } from "react";
import { Button } from "../../ui/button.tsx";
import { keep, kept } from "./kept.ts";
import styles from "./tip.module.css";

export type TipName = "place" | "pages" | "choose";

const listeners = new Set<() => void>();
const listen = (call: () => void) => {
  listeners.add(call);
  // Another window has it from there.
  window.addEventListener("storage", call);
  return () => {
    listeners.delete(call);
    window.removeEventListener("storage", call);
  };
};
const isGone = (name: TipName) => kept(`tip.${name}`) !== null;

/** The user has done it, or has read enough. */
export function learned(name: TipName) {
  if (isGone(name)) return;
  keep(`tip.${name}`, "gone");
  for (const call of listeners) call();
}

export function Tip({ name, className, children }: { name: TipName; className?: string; children: string }) {
  const gone = useSyncExternalStore(listen, () => isGone(name));
  if (gone) return null;
  return (
    <p className={className ? `${styles.tip} ${className}` : styles.tip}>
      <span>{children}</span>
      <Button kind="bare" icon="close" tip="Close this tip" onClick={() => learned(name)} />
    </p>
  );
}
