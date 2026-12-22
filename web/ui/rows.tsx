import type { ReactNode } from "react";
import { Dot, type State } from "./dot.tsx";
import styles from "./rows.module.css";

/** Things that are there, one under the other. `small`: only their names, several beside each other. */
export function Rows({ label, small, children }: { label: string; small?: boolean; children: ReactNode }) {
  return (
    <table className={small ? `${styles.rows} ${styles.small}` : styles.rows} aria-label={label}>
      <tbody>{children}</tbody>
    </table>
  );
}

/** One of them: what it is and how it is, what can be done with it, and under that whatever else there is to say. */
export function Row(props: {
  state?: State;
  title: string;
  /** Shown when the pointer is over the title. */
  tip?: string;
  about?: ReactNode;
  actions?: ReactNode;
  /** It is what the details are about. */
  on?: boolean;
  children?: ReactNode;
}) {
  return (
    <tr className={props.on ? styles.on : undefined} aria-current={props.on || undefined}>
      <td className={styles.what}>
        <b>
          {props.state && <Dot state={props.state} />}
          <span data-tip={props.tip}>{props.title}</span>
        </b>
        {props.about && <span className={styles.about}>{props.about}</span>}
      </td>
      {props.actions && <td className={styles.actions}>{props.actions}</td>}
      {props.children && <td className={styles.more}>{props.children}</td>}
    </tr>
  );
}
