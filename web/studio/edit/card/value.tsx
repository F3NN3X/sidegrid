import { useCallback } from "react";
import type { Look } from "../../../engine/values/readers.ts";
import type { Info } from "../../../engine/values/reading.ts";
import type { Value, ValueChange } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Text, useFieldGroup } from "../../../ui/field.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Switch } from "../../../ui/switch.tsx";
import type { How } from "../../files/document.ts";
import { useFormAround, useRead } from "../../form/around.tsx";
import { Line } from "../../form/line.tsx";
import { type Bounds, hasAny, levelsOf, setLevel } from "../../pick/value/levels.ts";
import { put } from "./changes.ts";
import styles from "./shown.module.css";
import type { Shown } from "./values.ts";

const USUAL = "";
const DECIMALS = [
  { value: USUAL, title: "Default" },
  ...["0", "1", "2", "3", "4"].map((n) => ({ value: n, title: n })),
];
/** From which number on it has another colour. */
const LEVELS = [
  { key: "lit", title: "Highlight from" },
  { key: "warning", title: "Warning from" },
  { key: "danger", title: "Critical from" },
] as const;

/** With the ends of its scale as the numbers they are now, where those are other values. */
function useEnds(info: Info): Info {
  const { names } = useFormAround();
  const { min, max } = info;
  const read = useCallback(
    (look: Look) => {
      const end = (bound: Value["min"]) => {
        const found =
          typeof bound === "string" && bound !== "auto" ? names.get(names.whole(bound)(look), look) : undefined;
        return typeof found === "number" ? found : bound;
      };
      return { min: end(min), max: end(max) };
    },
    [names, min, max],
  );
  return { ...info, ...useRead(read) };
}

interface Props {
  shown: Shown;
  /** What the card says of it so far. */
  change: ValueChange | undefined;
  onChange: (becomes: (now: ValueChange) => ValueChange, how: How) => void;
}

/** How one value is told on this card: what isn't said here is as its source has it, and that stands in the empty fields. */
export function ValueFields({ shown: { info, isNamed }, change = {}, onChange }: Props) {
  const set = <K extends keyof ValueChange>(key: K, value: ValueChange[K] | undefined, how: How = {}) =>
    onChange((now) => put(now, key, value), how);
  const back = (key: keyof ValueChange) => (change[key] === undefined ? undefined : () => set(key, undefined));
  const number = (key: "times" | "min" | "max", label: string, placeholder: string) => (
    <Line label={label} onReset={back(key)}>
      <NumberField value={change[key]} placeholder={placeholder} onValue={(next) => set(key, next, { as: key })} />
    </Line>
  );
  const end = (bound: unknown) => (typeof bound === "number" ? String(bound) : "Automatic");
  return (
    <>
      {(isNamed || change.label !== undefined) && (
        <Line isWide label="Name" onReset={back("label")}>
          <Text
            value={change.label ?? ""}
            placeholder={info.label}
            maxLength={60}
            onChange={({ target }) => set("label", target.value || undefined, { as: "label", isTyped: true })}
          />
        </Line>
      )}
      <Line isWide label="Unit" onReset={back("unit")}>
        <Text
          value={change.unit ?? ""}
          placeholder={info.unit ?? info.suffix ?? "None"}
          maxLength={12}
          onChange={({ target }) => set("unit", target.value || undefined, { as: "unit", isTyped: true })}
        />
      </Line>
      {number("times", "Multiplier", "1")}
      <Line isWide label="Decimals" onReset={back("decimals")}>
        <Choice
          options={DECIMALS}
          value={change.decimals === undefined ? USUAL : String(change.decimals)}
          onChange={({ target }) => set("decimals", target.value === USUAL ? undefined : Number(target.value))}
        />
      </Line>
      {number("min", "Minimum", end(info.min))}
      {number("max", "Maximum", info.unit === "%" && info.max === undefined ? "100" : end(info.max))}
      <Line label="Colours" isTall onReset={back("levels")}>
        <LevelFields info={info} change={change} onChange={onChange} />
      </Line>
    </>
  );
}

/** From which number on it has another colour. One of them changed takes the others along: they are the card's from then on. */
function LevelFields({ info, change, onChange }: { info: Info; change: ValueChange; onChange: Props["onChange"] }) {
  const known = useEnds(info);
  const levels = levelsOf(known, change);
  const set = <K extends keyof Bounds>(key: K, value: Bounds[K] | undefined, how: How = {}) =>
    onChange((now) => setLevel(known, now, key, value), how);
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset has its name in it, and this one stands over it.
    <div className={styles.levels} role="group" {...useFieldGroup()}>
      {LEVELS.map(({ key, title }) => (
        <Line key={key} label={title}>
          <NumberField
            value={levels?.[key]}
            placeholder={levels ? "Never" : "Automatic"}
            onValue={(next) => set(key, next, { as: key })}
          />
        </Line>
      ))}
      <Line label="Lower values are worse">
        <Switch
          checked={levels?.low === true}
          disabled={!hasAny(levels)}
          onChange={({ target }) => set("low", target.checked || undefined)}
        />
      </Line>
    </div>
  );
}
