import { type ComponentProps, createContext, type ReactNode, useContext, useId } from "react";
import styles from "./field.module.css";

interface Ids {
  id: string;
  /** Of the label, for what isn't one control but several. */
  label: string;
  hint?: string;
  /** Of why it isn't right. */
  wrong?: string;
}

const InField = createContext<Ids | undefined>(undefined);

/** What is in it belongs to no field: of several controls none can have the name of all of them. */
export const NoField = ({ children }: { children: ReactNode }) => <InField value={undefined}>{children}</InField>;

/** What a control inside a field is given, so the field's label is its name. */
export function useField() {
  const field = useContext(InField);
  const wrong = field?.wrong && { "aria-invalid": true, "aria-errormessage": field.wrong };
  return { id: field?.id, "aria-describedby": field?.hint, ...wrong };
}

/** The same for a control of several parts, such as segments. */
export function useFieldGroup() {
  const field = useContext(InField);
  return { "aria-labelledby": field?.label, "aria-describedby": field?.hint };
}

interface Props {
  label: string;
  /** What helps to fill it in. */
  hint?: ReactNode;
  /** Why what is in it was refused. It is an alert, so it isn't also the field's description: it would be read out twice. */
  wrong?: string;
  /** The label beside the control. Without it the label is over it. */
  across?: boolean;
  /** Stands behind the label, such as a button that takes back what was changed. */
  mark?: ReactNode;
  children: ReactNode;
}

/** One thing to fill in or to choose: a label, one control, and what helps. */
export function Field({ label, hint, wrong, across, mark, children }: Props) {
  const id = useId();
  const ids = { id, label: `${id}l`, hint: hint ? `${id}h` : undefined, wrong: wrong ? `${id}w` : undefined };
  const classes = [styles.field, across && styles.across, across && hint && styles.hinted];
  return (
    <div className={classes.filter(Boolean).join(" ")}>
      <span className={styles.label}>
        <label id={ids.label} htmlFor={ids.id}>
          {label}
        </label>
        {mark}
      </span>
      <div className={styles.control}>
        <InField value={ids}>{children}</InField>
      </div>
      {wrong && (
        <small role="alert" className={styles.wrong} id={ids.wrong}>
          {wrong}
        </small>
      )}
      {hint && (
        <small className={styles.hint} id={ids.hint}>
          {hint}
        </small>
      )}
    </div>
  );
}

/** A line of text, or whatever else `type` says. */
export function Text({ className, ...rest }: ComponentProps<"input">) {
  return (
    <input
      type="text"
      autoComplete="off"
      spellCheck={false}
      className={[styles.text, className].filter(Boolean).join(" ")}
      {...useField()}
      {...rest}
    />
  );
}
