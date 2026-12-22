import { type KeyboardEvent, useRef } from "react";
import { useFieldGroup } from "./field.tsx";
import { Icon, type IconName } from "./icon.tsx";
import styles from "./segments.module.css";

interface Props<T extends string> {
  options: readonly { value: T; title: string; icon?: IconName; off?: boolean }[];
  /** None: nothing is chosen. */
  value?: T;
  onValue: (value: T) => void;
  /** Its name, outside a field. */
  label?: string;
}

/** One of a few, all seen at once. */
export function Segments<T extends string>({ options, value, onValue, label }: Props<T>) {
  const box = useRef<HTMLDivElement>(null);
  const free = options.filter((option) => !option.off);
  /** The one that Tab leads to. */
  const first = free.find((option) => option.value === value) ?? free[0];
  const onKeyDown = (event: KeyboardEvent) => {
    const steps = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!steps) return;
    event.preventDefault();
    const at = free.findIndex((option) => option.value === (event.target as HTMLElement).dataset.value);
    const next = free[(at + steps + free.length) % free.length];
    if (!next) return;
    onValue(next.value);
    box.current?.querySelector<HTMLElement>(`[data-value="${CSS.escape(next.value)}"]`)?.focus();
  };
  return (
    <div
      ref={box}
      className={styles.segments}
      role="radiogroup"
      {...useFieldGroup()}
      aria-label={label}
      onKeyDown={onKeyDown}
    >
      {options.map((option) => (
        // biome-ignore lint/a11y/useSemanticElements: a radio button of the browser can't have an icon in it.
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={option.value === value}
          tabIndex={option === first ? 0 : -1}
          data-value={option.value}
          disabled={option.off}
          onClick={() => onValue(option.value)}
        >
          {option.icon && <Icon name={option.icon} />}
          {option.title}
        </button>
      ))}
    </div>
  );
}
