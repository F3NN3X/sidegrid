import type { ReactNode } from "react";
import { Tips } from "../../ui/tip.tsx";
import { useClosing } from "./closing.ts";
import { useFocusKept } from "./focus.ts";
import styles from "./frame.module.css";
import { useLook } from "./look.ts";
import top from "./top.module.css";
import { Line } from "./top.tsx";
import { LeaveQuestion } from "./unsaved.tsx";

/** A window beside the studio: the top line, and what it is for. */
export function Beside({ title, children }: { title: string; children: ReactNode }) {
  useLook();
  useFocusKept();
  useClosing();
  return (
    <div className={styles.frame}>
      <Line>
        <div className={top.own}>
          <h1>{title}</h1>
        </div>
      </Line>
      <main className={styles.beside} tabIndex={-1}>
        {children}
      </main>
      <LeaveQuestion />
      <Tips />
    </div>
  );
}
