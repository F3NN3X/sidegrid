import type { ReactNode } from "react";
import { Field } from "../../ui/field.tsx";
import { Icon, type IconName } from "../../ui/icon.tsx";
import styles from "./line.module.css";

interface Props {
  label: string;
  hint?: ReactNode;
  /** The control has the whole width, under its label. */
  isTall?: boolean;
  /** The control is as wide as those of the other lines, such as a field to type in. */
  isWide?: boolean;
  /** Takes back what was changed. Undefined: nothing was. */
  onReset?: () => void;
  /** What else can be done with it, behind its name. `isWritten`: there is room for its words. */
  more?: { icon: IconName; tip: string; isWritten?: boolean; onPress: () => void };
  children: ReactNode;
}

/** One setting: its name, its control, and what puts it back to how it was before anybody changed it. */
export function Line({ label, hint, isTall, isWide, onReset, more, children }: Props) {
  const reset = onReset && (
    <button
      type="button"
      className={styles.reset}
      aria-label={`Reset ${label}`}
      data-tip="Changed. Reset to default"
      onClick={(event) => {
        // The button goes with what it did: the keys go on at the control.
        const line = event.currentTarget.closest(`.${styles.line}`);
        onReset();
        line?.querySelector<HTMLElement>(CONTROLS)?.focus();
      }}
    >
      <Icon name="undo" />
    </button>
  );
  const mark = (reset || more) && (
    <>
      {reset}
      {more && (
        <button
          type="button"
          className={more.isWritten ? `${styles.reset} ${styles.written}` : styles.reset}
          aria-label={`${more.tip}: ${label}`}
          data-tip={more.isWritten ? undefined : more.tip}
          onClick={more.onPress}
        >
          <Icon name={more.icon} />
          {more.isWritten && more.tip}
        </button>
      )}
    </>
  );
  return (
    <div className={styles.line}>
      <Field label={label} hint={hint} across={!isTall} mark={mark}>
        {isWide ? <div className={styles.wide}>{children}</div> : children}
      </Field>
    </div>
  );
}

const CONTROLS = `input, select, textarea, [role="radio"][tabindex="0"], button:not(.${styles.reset})`;
