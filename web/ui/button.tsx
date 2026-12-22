import type { ComponentProps, ReactNode } from "react";
import styles from "./button.module.css";
import { Icon, type IconName } from "./icon.tsx";

export interface ButtonProps extends ComponentProps<"button"> {
  /** main: the one thing to do here. bare: without a box, as in a head or a bar. bad: something goes for good. */
  kind?: "plain" | "main" | "bare" | "bad";
  icon?: IconName;
  /** Shown when the pointer is over it. It is the name too of one that is only an icon. */
  tip?: string;
}

export function Button({ kind = "plain", icon, tip, className, children, ...rest }: ButtonProps) {
  const classes = [styles.button, styles[kind], !children && styles.only, className];
  return (
    <button
      type="button"
      className={classes.filter(Boolean).join(" ")}
      aria-label={children ? undefined : tip}
      data-tip={tip}
      {...rest}
    >
      {icon && <Icon name={icon} />}
      {children && <span>{children}</span>}
    </button>
  );
}

/** Buttons beside each other, and under each other where there is no room. */
export const Buttons = ({ children }: { children: ReactNode }) => <div className={styles.buttons}>{children}</div>;
