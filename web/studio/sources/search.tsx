import type { ReactNode } from "react";
import { Text } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { wordsIn } from "../pick/value/found.ts";
import styles from "./section.module.css";

/** Whether each word that was typed is somewhere in these. */
export function finds(typed: string): (...texts: (string | undefined)[]) => boolean {
  const words = wordsIn(typed);
  return (...texts) => {
    const all = texts.join(" ").toLowerCase();
    return words.every((word) => all.includes(word));
  };
}

interface Props {
  label: string;
  placeholder: string;
  value: string;
  onValue: (value: string) => void;
  /** Stands beside it. */
  children?: ReactNode;
}

export function Search({ label, placeholder, value, onValue, children }: Props) {
  return (
    <div className={styles.tools}>
      <span className={styles.search}>
        <Icon name="search" />
        <Text
          type="search"
          aria-label={label}
          placeholder={placeholder}
          value={value}
          onChange={({ target }) => onValue(target.value)}
        />
      </span>
      {children && <span className={styles.count}>{children}</span>}
    </div>
  );
}
