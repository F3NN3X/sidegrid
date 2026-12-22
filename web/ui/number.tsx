import { type ComponentProps, useEffect, useRef, useState } from "react";
import { Text } from "./field.tsx";
import styles from "./number.module.css";

interface Props extends Omit<ComponentProps<"input">, "value" | "onChange" | "min" | "max"> {
  /** None: nothing is filled in. */
  value?: number;
  min?: number;
  max?: number;
  onValue: (value: number | undefined) => void;
}

/**
 * A number to type, or to step with the arrow keys. While it is typed it can be anything: it is told when the field is left or goes away,
 * or Enter is pressed, and then lies between the lowest and the highest.
 */
export function NumberField({ value, min = -Infinity, max = Infinity, step = 1, onValue, ...rest }: Props) {
  /** What is typed and not told yet. */
  const [typed, setTyped] = useState<string>();
  /** Tells it to whom it was typed for: when the field is left, it can be about something else already. */
  const waiting = useRef<() => void>(undefined);
  const within = (next: number) => Math.min(max, Math.max(min, next));
  const read = (text: string) => {
    if (text.trim() === "") return undefined;
    const next = Number(text.replace(",", "."));
    // What is no number changes nothing.
    return Number.isNaN(next) ? value : within(next);
  };
  const tell = (next: number | undefined) => next !== value && onValue(next);
  const type = (text: string) => {
    setTyped(text);
    waiting.current = () => tell(read(text));
  };
  const leave = () => {
    const last = waiting.current;
    waiting.current = undefined;
    setTyped(undefined);
    last?.();
  };
  useEffect(() => () => waiting.current?.(), []);
  const by = (steps: number) => {
    const now = (typed === undefined ? value : read(typed)) ?? 0;
    waiting.current = undefined;
    setTyped(undefined);
    // 0.1 + 0.2 is no number to show.
    tell(within(Number((now + steps * Number(step)).toFixed(6))));
  };
  return (
    <Text
      inputMode="decimal"
      {...rest}
      className={styles.number}
      value={typed ?? value ?? ""}
      onChange={(event) => type(event.target.value)}
      onBlur={leave}
      onKeyDown={(event) => {
        if (event.key === "Enter") leave();
        const steps = { ArrowUp: 1, ArrowDown: -1 }[event.key];
        if (!steps) return;
        event.preventDefault();
        by(event.shiftKey ? steps * 10 : steps);
      }}
    />
  );
}
