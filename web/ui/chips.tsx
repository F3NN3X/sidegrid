import styles from "./chips.module.css";

export interface Chip<T extends string> {
  value: T;
  title: string;
  /** How many there are of it, or another short word. */
  count?: number | string;
  /** Shown when the pointer is over it. */
  tip?: string;
}

interface Props<T extends string> {
  label: string;
  options: readonly Chip<T>[];
  value: T;
  onValue: (value: T) => void;
  /** There can be many: they stay on one line, which is scrolled. */
  isLine?: boolean;
}

/** Which of what is below is shown, with how many there are. */
export function Chips<T extends string>({ label, options, value, onValue, isLine }: Props<T>) {
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is for what is filled in.
    <div className={isLine ? `${styles.chips} ${styles.line}` : styles.chips} role="group" aria-label={label}>
      {options.map((one) => (
        <button
          key={one.value}
          type="button"
          aria-pressed={one.value === value}
          data-tip={one.tip}
          onClick={() => onValue(one.value)}
          // One that is reached with Tab can be out of sight.
          onFocus={({ currentTarget }) => currentTarget.scrollIntoView({ block: "nearest", inline: "nearest" })}
        >
          {one.title}
          {one.count !== undefined && <small> {one.count}</small>}
        </button>
      ))}
    </div>
  );
}
