import { type ComponentProps, useEffect, useRef, useState } from "react";
import { useField } from "./field.tsx";
import styles from "./slider.module.css";

interface Props extends Omit<ComponentProps<"input">, "type" | "value" | "min" | "max" | "onChange" | "onDrag"> {
  value: number;
  min?: number;
  max?: number;
  unit?: string;
  /** While it is dragged: for what is only shown. */
  onDrag?: (value: number) => void;
  /** It was let go there, or moved with a key: for what is saved. */
  onValue: (value: number) => void;
}

/** A number where about right is enough. What it is now stands beside it. */
export function Slider({ value, min = 0, max = 100, unit, onDrag, onValue, ...rest }: Props) {
  const own = useRef<HTMLInputElement>(null);
  const [dragged, setDragged] = useState<number>();
  const now = dragged ?? value;
  useEffect(() => {
    const input = own.current;
    // React has one event for both. The browser says "change" only when it is let go.
    const done = () => {
      setDragged(undefined);
      if (input) onValue(input.valueAsNumber);
    };
    input?.addEventListener("change", done);
    return () => input?.removeEventListener("change", done);
  }, [onValue]);
  const part = max > min ? (now - min) / (max - min) : 0;
  return (
    <span className={styles.slider}>
      <input
        ref={own}
        type="range"
        {...useField()}
        {...rest}
        style={{ "--part": part } as React.CSSProperties}
        min={min}
        max={max}
        value={now}
        onChange={(event) => {
          setDragged(event.target.valueAsNumber);
          onDrag?.(event.target.valueAsNumber);
        }}
      />
      <output>
        {now}
        {unit && ` ${unit}`}
      </output>
    </span>
  );
}
