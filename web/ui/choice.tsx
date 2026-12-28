import type { ComponentProps } from "react";
import styles from "./choice.module.css";
import { useField } from "./field.tsx";
import { Icon } from "./icon.tsx";

interface Props extends Omit<ComponentProps<"select">, "children" | "value" | "defaultValue"> {
  value?: string;
  defaultValue?: string;
  options: readonly { value: string; title: string }[];
}

/** One of several, from a list that opens. For a few short ones there are segments. */
export function Choice({ options, className, ...rest }: Props) {
  const chosen = rest.value ?? rest.defaultValue;
  // The browser would show the first one instead.
  const isGone = chosen !== undefined && !options.some((option) => option.value === chosen);
  return (
    <span className={[styles.choice, className].filter(Boolean).join(" ")}>
      <select {...useField()} {...rest}>
        {isGone && <option value={chosen}>{chosen ? `${chosen} unavailable. Choose another.` : "No selection"}</option>}
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.title}
          </option>
        ))}
      </select>
      <Icon name="down" />
    </span>
  );
}
