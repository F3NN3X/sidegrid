import { type ReactNode, useId } from "react";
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
  /** A press anywhere on it, but for what else can be pressed in it. Its title is the button. */
  onOpen?: () => void;
  /** The name of that button, where another one has the title too. */
  called?: string;
  /** A word at its end on what a press is for, where that isn't only looking. */
  hint?: string;
  /** It is what the details are about. */
  on?: boolean;
  children?: ReactNode;
}) {
  const id = useId();
  const classes = [props.on && styles.on, props.onOpen && styles.opens].filter(Boolean).join(" ");
  return (
    <tr className={classes || undefined} aria-current={props.on || undefined}>
      <td className={styles.what}>
        <b>
          {props.state && <Dot state={props.state} />}
          {props.onOpen ? (
            <button
              type="button"
              aria-label={props.called}
              data-tip={props.tip}
              aria-describedby={`${id}a ${id}h`}
              onClick={props.onOpen}
            >
              {props.title}
            </button>
          ) : (
            <span data-tip={props.tip}>{props.title}</span>
          )}
        </b>
        {props.about && (
          <span id={`${id}a`} className={styles.about}>
            {props.about}
          </span>
        )}
      </td>
      {props.hint && (
        <td id={`${id}h`} className={styles.hint}>
          {props.hint}
        </td>
      )}
      {props.actions && <td className={styles.actions}>{props.actions}</td>}
      {props.children && <td className={styles.more}>{props.children}</td>}
    </tr>
  );
}
