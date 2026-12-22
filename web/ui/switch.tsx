import type { ComponentProps, ReactNode } from "react";
import { useField } from "./field.tsx";
import styles from "./switch.module.css";

/** On or off. Alone it needs a name; in a field it has the field's. */
export function Switch(props: Omit<ComponentProps<"input">, "type">) {
  // biome-ignore lint/a11y/useAriaPropsForRole: the browser says whether a checkbox is on.
  return <input type="checkbox" role="switch" className={styles.switch} {...useField()} {...props} />;
}

/** A yes to a sentence, or with `type="radio"` one of a few: what is said stands beside it, over as many lines as it needs. */
export function Tick({ children, ...rest }: ComponentProps<"input"> & { children: ReactNode }) {
  return (
    <label className={styles.tick}>
      <input type="checkbox" {...rest} />
      <span>{children}</span>
    </label>
  );
}
