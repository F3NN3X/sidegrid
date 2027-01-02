import { type ReactNode, useId } from "react";
import styles from "./cards.module.css";
import { Dot, type State } from "./dot.tsx";

/** Things that are there, as many beside each other as there is room for. `small`: no more than their names. `isOne`: one under the other. */
export function Cards(props: { label: string; small?: boolean; isOne?: boolean; children: ReactNode }) {
  const { label, small, isOne, children } = props;
  const classes = [styles.cards, small && styles.small, isOne && styles.one].filter(Boolean).join(" ");
  return (
    <ul className={classes} aria-label={label}>
      {children}
    </ul>
  );
}

/** One of them. A press anywhere on it opens it, and its title is the button. */
export function Card(props: {
  icon: ReactNode;
  title: string;
  /** How it is: a word, and the dot before it. */
  state?: State;
  word?: string;
  /** One quiet line. */
  about?: string;
  /** The one sentence that helps, where something is needed. */
  help?: string;
  /** What a press is for, where that isn't only looking. */
  hint?: ReactNode;
  /** It gives nothing now, and nothing is to be done about it. */
  isFlat?: boolean;
  /** It is what the details are about. */
  on?: boolean;
  onOpen: () => void;
}) {
  const id = useId();
  const { icon, title, state, word, about, help, hint } = props;
  return (
    <li
      className={props.isFlat ? styles.flat : undefined}
      aria-labelledby={`${id}t`}
      aria-current={props.on || undefined}
    >
      <div className={styles.head}>
        {icon}
        <button type="button" id={`${id}t`} aria-describedby={`${id}s ${id}a ${id}h`} onClick={props.onOpen}>
          {title}
        </button>
        {word && (
          <span id={`${id}s`} className={styles.state}>
            {state && <Dot state={state} />}
            {word}
          </span>
        )}
        {hint && (
          <span id={`${id}h`} className={styles.hint}>
            {hint}
          </span>
        )}
      </div>
      {about && (
        <span id={`${id}a`} className={styles.about}>
          {about}
        </span>
      )}
      {help && (
        <span id={`${id}h`} className={`${styles.help} ${state ? styles[state] : ""}`}>
          {help}
        </span>
      )}
    </li>
  );
}
