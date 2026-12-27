import { type ComponentProps, useEffect, useRef, useState } from "react";
import { Text } from "../../ui/field.tsx";
import styles from "./draft.module.css";

interface Props extends Omit<ComponentProps<"input">, "value" | "onChange"> {
  value: string;
  /** Why it can't be this, in a sentence. Undefined: it can. */
  wrong: (typed: string) => string | undefined;
  onValue: (value: string) => void;
}

/** A line of text that can't be anything: it is told as long as it is right. Otherwise it says why, and is as it was once it is left. */
export function Draft({ value, wrong, onValue, onBlur, ...rest }: Props) {
  const [typed, setTyped] = useState<string>();
  const why = typed === undefined ? undefined : wrong(typed);
  return (
    <span className={styles.draft}>
      <Text
        {...rest}
        aria-invalid={why !== undefined}
        value={typed ?? value}
        onChange={({ target }) => {
          const isRight = wrong(target.value) === undefined;
          setTyped(isRight ? undefined : target.value);
          if (isRight) onValue(target.value);
        }}
        onBlur={(event) => {
          setTyped(undefined);
          onBlur?.(event);
        }}
      />
      {why && <small role="alert">{why}</small>}
    </span>
  );
}

/** A date and a time. While only a part of it is typed the browser has none, and nothing is told. */
export function Moment({ value, onValue }: { value: string; onValue: (value: string) => void }) {
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const own = field.current;
    if (own && own.value !== value && !own.validity.badInput) own.value = value;
  }, [value]);
  return (
    <Text
      ref={field}
      type="datetime-local"
      defaultValue={value}
      onChange={({ target }) => !target.validity.badInput && onValue(target.value)}
    />
  );
}
