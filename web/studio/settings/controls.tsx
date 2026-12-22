// What the settings are changed with. Each makes a part for one place in the file; what is usual isn't written there.
import { type FormEvent, type ReactNode, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Text } from "../../ui/field.tsx";
import { Segments } from "../../ui/segments.tsx";
import { Switch } from "../../ui/switch.tsx";
import styles from "./settings.module.css";

export interface Controlled {
  /** As it is in the file. Undefined: the usual one. */
  value: unknown;
  onValue: (value: unknown) => void;
}
export type Control = (given: Controlled) => ReactNode;

interface Option {
  value: string;
  title: string;
}

export const onOff =
  (usual: boolean): Control =>
  ({ value, onValue }) => (
    <Switch
      checked={(value ?? usual) === true}
      onChange={({ target }) => onValue(target.checked === usual ? undefined : target.checked)}
    />
  );

export const oneOf =
  (usual: string, options: Option[]): Control =>
  ({ value, onValue }) => (
    <Segments
      options={options}
      value={String(value ?? usual)}
      onValue={(next) => onValue(next === usual ? undefined : next)}
    />
  );

/** From a list that opens. `read`: what the file has for it, when that isn't text. */
export const fromList =
  (usual: string, options: Option[], read: (value: string) => unknown = String): Control =>
  ({ value, onValue }) => {
    const chosen = String(value ?? usual);
    // By hand anything can be written.
    const all = options.some((option) => option.value === chosen)
      ? options
      : [...options, { value: chosen, title: chosen }];
    return (
      <Choice
        value={chosen}
        options={all}
        onChange={({ target }) => onValue(target.value === usual ? undefined : read(target.value))}
      />
    );
  };

interface Typed {
  placeholder: string;
  /** What is written for what was typed, or why it can't be. */
  read: (typed: string) => { value: string } | { why: string };
}

type LineProps = Typed & { show: (value: string) => string };
export const line =
  (props: LineProps): Control =>
  (given) => <OneLine {...props} {...given} />;

/** A line of text. It counts when the field is left or Enter is pressed. What can't be stays there, and why is said. */
function OneLine({ placeholder, read, show, value, onValue }: LineProps & Controlled) {
  const [typed, setTyped] = useState<string>();
  const [why, setWhy] = useState<string>();
  const now = typeof value === "string" ? show(value) : "";
  const forget = () => {
    setTyped(undefined);
    setWhy(undefined);
  };
  const tell = () => {
    if (typed === undefined) return;
    const found = typed.trim() ? read(typed) : { value: undefined };
    if ("why" in found) return setWhy(found.why);
    forget();
    if (found.value !== value) onValue(found.value);
  };
  return (
    <span className={styles.typed}>
      <Text
        value={typed ?? now}
        placeholder={placeholder}
        maxLength={300}
        aria-invalid={why !== undefined}
        onChange={({ target }) => {
          setTyped(target.value);
          setWhy(undefined);
        }}
        onBlur={tell}
        onKeyDown={(event) => {
          if (event.key === "Enter") tell();
          if (event.key === "Escape") forget();
        }}
      />
      {why && <small role="alert">{why}</small>}
    </span>
  );
}

const MOST = 20;

type LinesProps = Typed & { what: string };
export const lines =
  (props: LinesProps): Control =>
  (given) => <SomeLines {...props} {...given} />;

/** Several lines of text, each once. */
function SomeLines({ placeholder, read, what, value, onValue }: LinesProps & Controlled) {
  const items = (value as string[] | undefined) ?? [];
  const field = useRef<HTMLInputElement>(null);
  const [why, setWhy] = useState<string>();
  const add = (event: FormEvent) => {
    event.preventDefault();
    const input = field.current;
    if (!input?.value.trim()) return;
    const found = read(input.value);
    if ("why" in found) return setWhy(found.why);
    setWhy(undefined);
    input.value = "";
    if (!items.some((item) => item.toLowerCase() === found.value.toLowerCase())) onValue([...items, found.value]);
  };
  const remove = (item: string) => {
    const rest = items.filter((one) => one !== item);
    onValue(rest.length > 0 ? rest : undefined);
    field.current?.focus();
  };
  return (
    <div className={styles.lines}>
      {items.length > 0 && (
        <ul>
          {items.map((item) => (
            <li key={item}>
              <span>{item}</span>
              <Button kind="bare" icon="close" tip={`Remove ${item}`} onClick={() => remove(item)} />
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={add}>
        <Text
          ref={field}
          placeholder={placeholder}
          maxLength={300}
          disabled={items.length >= MOST}
          aria-invalid={why !== undefined}
          onChange={() => setWhy(undefined)}
        />
        <Button type="submit" aria-label={`Add ${what}`} disabled={items.length >= MOST}>
          Add
        </Button>
      </form>
      {why && <small role="alert">{why}</small>}
    </div>
  );
}
