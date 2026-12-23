import type { ReactNode } from "react";
import { Tips } from "../../ui/tip.tsx";
import { useHelpKeys } from "../help/open.ts";
import { useClosing } from "./closing.ts";
import { useFocusKept } from "./focus.ts";
import styles from "./frame.module.css";
import { useLook } from "./look.ts";
import { Messages } from "./messages.tsx";
import { useParts } from "./parts.ts";
import { Line } from "./title-line.tsx";
import top from "./top.module.css";
import { LeaveQuestion } from "./unsaved.tsx";

interface Props {
  title: string;
  /** What else is in the top line. */
  tools?: ReactNode;
  /** Saves what waits, before the window closes. */
  save?: () => Promise<unknown>;
  children: ReactNode;
}

/** A window beside the studio: the top line, and what it is for. */
export function Beside({ title, tools, save, children }: Props) {
  useLook();
  useFocusKept();
  useParts();
  useClosing(save);
  useHelpKeys();
  return (
    <div className={styles.frame}>
      <Line>
        <div className={top.own}>
          <h1>{title}</h1>
          {tools}
        </div>
      </Line>
      <main className={styles.beside} tabIndex={-1}>
        {children}
      </main>
      <Messages />
      <LeaveQuestion />
      <Tips />
    </div>
  );
}
