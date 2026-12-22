import type { ReactNode } from "react";
import { Button } from "../../ui/button.tsx";
import styles from "./kept.module.css";

/** Something that can't be changed here, in words. It stays as it is until the user takes all of it away. */
export function Kept({ children, away, onAway }: { children: ReactNode; away?: string; onAway?: () => void }) {
  return (
    <div className={styles.kept}>
      <span>{children}</span>
      {onAway && <Button onClick={onAway}>{away ?? "Take it away"}</Button>}
    </div>
  );
}
