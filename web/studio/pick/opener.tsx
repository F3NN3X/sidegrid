import { type ReactNode, useId, useState } from "react";
import { useField, useFieldGroup } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import styles from "./opener.module.css";

interface Props {
  /** What is chosen, or that nothing is. */
  children: ReactNode;
  /** Stands in front of that. */
  sign?: ReactNode;
  /** What that is. */
  popup?: "listbox" | "dialog";
  /** What it opens, beside the button. */
  opens: (by: Element, close: () => void) => ReactNode;
}

/** A button with what is chosen on it. It opens all that there is to choose from. */
export function Opener({ children, sign, popup = "listbox", opens }: Props) {
  const [by, setBy] = useState<Element>();
  const own = useId();
  const field = useField();
  const label = useFieldGroup()["aria-labelledby"];
  return (
    <>
      <button
        {...field}
        type="button"
        className={styles.opener}
        aria-haspopup={popup}
        aria-expanded={by !== undefined}
        aria-labelledby={label && `${label} ${own}`}
        onClick={(event) => setBy(event.currentTarget)}
      >
        {sign}
        <span id={own}>{children}</span>
        <Icon name="down" />
      </button>
      {by && opens(by, () => setBy(undefined))}
    </>
  );
}
