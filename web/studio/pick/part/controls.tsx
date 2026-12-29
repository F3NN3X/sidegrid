import type { ReactNode } from "react";
import { own } from "../../../engine/own.ts";
import type { Actions, AnyIcon, Condition } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Switch } from "../../../ui/switch.tsx";
import type { How } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { useFormAround } from "../../form/around.tsx";
import { Draft } from "../../form/draft.tsx";
import { Line } from "../../form/line.tsx";
import { GONE } from "../../form/settings.ts";
import { inWords } from "../../form/words.ts";
import { ActionChooser } from "../action/action.tsx";
import { wrongIn } from "../braces.ts";
import { ConditionChooser } from "../condition/condition.tsx";
import { IconChoice } from "../icon/icon.tsx";
import { ValueButton } from "../value/button.tsx";
import { useNameOf } from "../value/now.ts";
import styles from "./controls.module.css";
import { COLOURS, type Control, type Field, ROLES } from "./fields.ts";
import { LONGEST } from "./limits.ts";
import { type Spec, settingsIn } from "./parts.ts";
import { type InfoOf, withValue } from "./put.ts";
import { settingOf, tieOf } from "./settings.ts";
import type { Fields } from "./words.ts";

/** What a field changes of its part. Undefined: nothing. */
export type SetSpec = (to: (spec: Spec) => Spec | undefined, how?: How) => void;

interface Props {
  field: Field;
  spec: Spec;
  /** What each one of the list has that the part goes through. */
  fields: Fields;
  /** How a value is written in this widget. */
  written: (id: string) => string;
  setSpec: SetSpec;
  /** The titles of settings, and the way to one of them. */
  settingTitle: (id: string) => string | undefined;
  onSetting: (id: string) => void;
  /** Lets each card choose it. Undefined: there are as many settings as there can be. */
  onTie?: (field: Field) => void;
  /** What the button for that says. */
  tieTip?: string;
  /** What a setting is as long as no card chose anything. */
  usualOf: (id: string) => unknown;
}

const TALL: readonly Control["is"][] = ["value", "values", "text", "condition", "action", "roles"];
const NONE = "";

/** One thing that can be said of a part, with what is said of it now. What the control has no way to show is told as it stands, and stays. */
export function FieldLine(props: Props) {
  const { field, spec, setSpec, settingTitle, onSetting, onTie, tieTip, usualOf } = props;
  const { key, title, hint, control, isNeeded } = field;
  const value = spec[key];
  const isMap = key === "state" && typeof value === "object";
  const back = () => setSpec((now) => put(now as Record<string, unknown>, key, undefined) as Spec);
  const led = settingsIn({ [key]: value }).filter((id) => settingTitle(id) !== undefined);
  // What a condition or an action has in it says itself how it is taken away.
  const hasOwnWay = control.is === "condition" || control.is === "action" || control.is === "switch";
  const tied = settingOf(value);
  const usual = tied === undefined ? undefined : usualOf(tied);
  const canUntie = usual !== undefined && !Array.isArray(usual) && !(usual === "" && isNeeded);
  const canTie = onTie && tieOf(field, value) !== undefined;
  const isTall = TALL.includes(control.is) || isMap || key === "size";
  return (
    <Line
      label={title}
      hint={hint}
      isTall={isTall}
      isWide={!isTall && control.is !== "switch" && control.is !== "number"}
      onReset={value === undefined || isNeeded || hasOwnWay ? undefined : back}
      more={
        canTie
          ? { icon: "tag", tip: tieTip ?? "Customise per card", isWritten: isTall, onPress: () => onTie(field) }
          : undefined
      }
    >
      <div className={styles.control}>
        <Inside {...props} value={value} />
        {led.map((id) => (
          <Button key={id} kind="bare" className={styles.led} onClick={() => onSetting(id)}>
            {`Use setting “${settingTitle(id)}”`}
          </Button>
        ))}
        {canUntie && (
          <Button
            kind="bare"
            className={styles.led}
            onClick={() => setSpec((now) => put(now as Record<string, unknown>, key, usual) as Spec)}
          >
            Same for all cards
          </Button>
        )}
      </div>
    </Line>
  );
}

/** Something that stays as it is. */
const AsItStands = ({ children }: { children: ReactNode }) => <span className={styles.stands}>{children}</span>;

function Inside({ field, spec, value, fields, written, setSpec }: Props & { value: unknown }) {
  const { key, control, isNeeded, title } = field;
  const nameOf = useNameOf();
  const { names } = useFormAround();
  const infoOf: InfoOf = (name) => (isOfItem(name) && own(fields, name.slice("item.".length))) || names.info(name);
  const set = (next: unknown, how?: How) =>
    setSpec((now) => put(now as Record<string, unknown>, key, next) as Spec, {
      ...how,
      as: how?.as && `${key} ${how.as}`,
    });
  /** From what it is by now: what was drawn can be older. */
  const change: RoleProps["onChange"] = (to, how) =>
    setSpec(
      (now) => {
        const next = to(now[key]);
        return next === GONE ? undefined : (put(now as Record<string, unknown>, key, next) as Spec);
      },
      { ...how, as: how?.as && `${key} ${how.as}` },
    );
  switch (control.is) {
    case "value":
      return (
        <OneValue
          {...{ value, fields, only: control.only }}
          none={isNeeded ? undefined : "None"}
          onValue={(id) =>
            setSpec((now) => (id ? withValue(now, key, id === value ? id : written(id), infoOf) : drop(now, key)))
          }
        />
      );
    case "values":
      return (
        <Several {...{ spec, value, fields, written, setSpec }} name={key} most={control.most} least={control.least} />
      );
    case "text":
      return <TextWithValues {...{ fields, written }} value={value} isNeeded={isNeeded} onValue={set} />;
    case "choice": {
      if (value !== undefined && typeof value !== "string") break;
      const known = control.options.some((one) => one.value === value) || value === undefined;
      const options = known
        ? control.options
        : [...control.options, { value: value as string, title: nameOf(value as string) }];
      if (key === "size")
        return (
          <Segments label={title} options={options} value={value as string | undefined} onValue={(next) => set(next)} />
        );
      return (
        <Choice
          options={[{ value: NONE, title: "As it comes" }, ...options]}
          value={(value as string | undefined) ?? NONE}
          onChange={({ target }) => set(target.value || undefined)}
        />
      );
    }
    case "number":
      if (typeof value === "string") return <AsItStands>{value === "auto" ? "By itself" : nameOf(value)}</AsItStands>;
      return (
        <NumberField
          className={styles.number}
          value={value as number | undefined}
          min={control.min}
          max={control.max}
          onValue={(next) => set(next, { as: "typed" })}
        />
      );
    case "switch":
      if (typeof value === "string") return <AsItStands>{nameOf(value)}</AsItStands>;
      return <Switch checked={value === true} onChange={({ target }) => set(target.checked || undefined)} />;
    case "icon":
      return (
        <IconChoice
          value={(value ?? "") as AnyIcon}
          none="None"
          onValue={(next, isTyped) =>
            (next || !isNeeded) && set(next || undefined, isTyped ? { as: "typed", isTyped } : undefined)
          }
        />
      );
    case "colour":
      return <Colour value={value} nameOf={nameOf} onChange={change} />;
    case "roles":
      return <Roles of={spec[control.of]} value={value} nameOf={nameOf} onChange={change} />;
    case "condition":
      return (
        <ConditionChooser
          value={value as Condition | undefined}
          none={control.none}
          onChange={(to, how) => change((now) => to(now as Condition | undefined), how)}
        />
      );
    case "action":
      return (
        <ActionChooser
          label={title}
          value={value as Actions | undefined}
          none="Nothing"
          onChange={(to, how) => change((now) => to(now as Actions | undefined), how)}
        />
      );
  }
  return <AsItStands>{JSON.stringify(value)}</AsItStands>;
}

const drop = (spec: Spec, key: string) => put(spec as Record<string, unknown>, key, undefined) as Spec;

const PLAIN_NAME = /^[\w-]+(\.[\w@-]+)+$/;
const isOfItem = (name: string) => /^\{?(item\.|n\b)/.test(name);

interface OneProps {
  value: unknown;
  fields: Fields;
  only?: Parameters<typeof ValueButton>[0]["only"];
  none?: string;
  /** Such as `item.name`, or a value by its whole name. Empty: none. */
  onValue: (name: string) => void;
}

/** One value: a field of the list it is in, or any there is. */
export function OneValue({ value, fields, only, none, onValue }: OneProps) {
  const { names } = useFormAround();
  const nameOf = useNameOf();
  const now = typeof value === "string" ? value : NONE;
  const its = Object.entries(fields).filter(
    ([, { type = "number" }]) => !only || (only as readonly unknown[]).includes(type),
  );
  const isPlain = now === NONE || (PLAIN_NAME.test(now) && !isOfItem(now) && !/^(set|my|take)\./.test(now));
  const choice = its.length > 0 && (
    <Choice
      aria-label="Per list item"
      options={[
        ...(isOfItem(now) && its.some(([id]) => `item.${id}` === now)
          ? []
          : [{ value: now, title: nameOf(now) || "Choose one" }]),
        ...its.map(([id, { label }]) => ({ value: `item.${id}`, title: label ?? inWords(id) })),
      ]}
      value={now}
      onChange={({ target }) => onValue(target.value)}
    />
  );
  if (choice && (isOfItem(now) || !isPlain))
    return (
      <>
        {choice}
        <ValueButton label="Another value" chosen="" only={only} onChoose={onValue} />
      </>
    );
  if (!isPlain)
    return (
      <>
        <AsItStands>{nameOf(now)}</AsItStands>
        <ValueButton label="Another value" chosen="" only={only} onChoose={onValue} />
      </>
    );
  // The list knows a value of the widget's own plugin by its whole name.
  const whole = now.startsWith("this.") ? (names.command(now) ?? now) : now;
  return (
    <>
      <ValueButton chosen={whole} only={only} none={none} onChoose={(id) => onValue(id === whole ? now : id)} />
      {choice}
    </>
  );
}

/** What stands beside each of the values, in the same order. */
const BESIDE = ["roles", "when", "names"];

type SeveralProps = Pick<Props, "spec" | "fields" | "written" | "setSpec"> & {
  value: unknown;
  name: string;
  most: number;
  least: number;
};

/** Several values in their order. One alone can stand in the file without a list. */
function Several({ value, name, most, least, fields, written, setSpec }: SeveralProps) {
  const all = Array.isArray(value) ? value : value === undefined ? [] : [value];
  const change = (to: (list: unknown[]) => unknown) =>
    setSpec((now) => {
      const had = now[name];
      return { ...now, [name]: to(Array.isArray(had) ? had : had === undefined ? [] : [had]) } as Spec;
    });
  const without = (i: number) =>
    setSpec((now) => {
      const had = now[name];
      if (!Array.isArray(had)) return undefined;
      const rest = Object.entries(now).map(([key, one]) =>
        key === name || (BESIDE.includes(key) && Array.isArray(one))
          ? [key, (one as unknown[]).toSpliced(i, 1)]
          : [key, one],
      );
      return Object.fromEntries(rest) as Spec;
    });
  return (
    <div className={styles.several}>
      {all.map((one, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the place is what each of them is.
        <div key={i}>
          <div className={styles.control}>
            <OneValue
              value={one}
              fields={fields}
              only={["number"]}
              onValue={(id) =>
                change((list) => {
                  const next = list.with(i, id === one ? id : written(id));
                  return Array.isArray(value) ? next : next[0];
                })
              }
            />
          </div>
          {all.length > least && (
            <Button kind="bare" icon="close" tip={`Remove value ${i + 1}`} onClick={() => without(i)} />
          )}
        </div>
      ))}
      {all.length < most && (
        <ValueButton
          label="Another one"
          chosen=""
          only={["number"]}
          onChoose={(id) => change((list) => [...list, written(id)])}
        />
      )}
    </div>
  );
}

interface TextProps extends Pick<Props, "fields" | "written"> {
  value: unknown;
  isNeeded: boolean | undefined;
  onValue: (next: string | undefined, how?: How) => void;
}

/** What stands in braces only where it stands: of the item, of the settings, or of what the widget remembers. */
const HERE = /^(item\..+|n|now|my\..+|take\..+|connections?\b.*)$/;

/** A text with values in it, in braces. One from the list is put at its end. */
export function TextWithValues({ value, fields, written, isNeeded, onValue }: TextProps) {
  const { names } = useFormAround();
  if (value !== undefined && typeof value !== "string") return <AsItStands>{JSON.stringify(value)}</AsItStands>;
  const now = value ?? NONE;
  const isThere = (name: string) =>
    HERE.test(name) ||
    now.includes(name) ||
    names.about(name) !== undefined ||
    (name.startsWith("set.") && own(names.settings(), name.split(".")[1] ?? "") !== undefined);
  const add = (name: string) => onValue(`${now}${now && !now.endsWith(" ") ? " " : ""}{${name}}`);
  const its = Object.entries(fields);
  return (
    <>
      <Draft
        value={now}
        maxLength={LONGEST.text}
        wrong={(typed) => wrongIn(typed, isThere)}
        onValue={(next) => onValue(next || isNeeded ? next : undefined, { as: "typed", isTyped: true })}
      />
      <span className={styles.adds}>
        <ValueButton label="Insert value" chosen="" onChoose={(id) => add(written(id))} />
        {its.length > 0 && (
          <Choice
            aria-label="Insert item field"
            options={[
              { value: NONE, title: "Item field…" },
              ...its.map(([id, { label }]) => ({ value: `item.${id}`, title: label ?? inWords(id) })),
            ]}
            value={NONE}
            onChange={({ target }) => target.value && add(target.value)}
          />
        )}
      </span>
    </>
  );
}

interface RoleProps {
  value: unknown;
  nameOf: (name: string) => string;
  /** GONE: nothing is changed. */
  onChange: (to: (now: unknown) => unknown, how?: How) => void;
}
const isWords = (value: unknown): value is Record<string, Condition> => typeof value === "object" && value !== null;
const [USUAL, WORD_BY] = ["", "by"];

/** By what it means: one word, what a value says, or a condition for each word. */
function Colour({ value, nameOf, onChange }: RoleProps) {
  if (isWords(value)) {
    const all = Object.entries(value);
    return (
      <div className={styles.words}>
        {all.map(([word, when]) => (
          <Line key={word} isTall label={`${COLOURS.find((one) => one.value === word)?.title ?? word}, while`}>
            <ConditionChooser
              value={when}
              onChange={(to, how) =>
                onChange(
                  (now) => {
                    if (!isWords(now)) return GONE;
                    const next = to(own(now, word));
                    if (next === GONE) return GONE;
                    const rest = put(now as Record<string, unknown>, word, next);
                    return Object.keys(rest).length > 0 ? rest : undefined;
                  },
                  { ...how, as: how?.as && `${word} ${how.as}` },
                )
              }
            />
          </Line>
        ))}
      </div>
    );
  }
  const isWord = value === undefined || COLOURS.some((one) => one.value === value);
  return (
    <Choice
      options={[
        { value: USUAL, title: "As its value says" },
        ...(isWord ? [] : [{ value: WORD_BY, title: `As ${nameOf(String(value))} says` }]),
        ...COLOURS,
      ]}
      value={isWord ? ((value as string | undefined) ?? USUAL) : WORD_BY}
      onChange={({ target }) => target.value !== WORD_BY && onChange(() => target.value || undefined)}
    />
  );
}

/** A colour for each line or ring, in the order of its values. */
function Roles({ of, value, nameOf, onChange }: RoleProps & { of: unknown }) {
  const names = [of].flat().filter((one) => typeof one === "string");
  const had = Array.isArray(value) ? (value as string[]) : [];
  /** What those have that nobody said anything of. */
  const usual = (i: number) => (i === 0 ? "lit" : `series-${Math.min(i + 1, 6)}`);
  return (
    <div className={styles.several}>
      {names.map((name, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the place is what each of them is.
        <Line key={i} isWide label={nameOf(name)}>
          <Choice
            options={[...(had[i] === undefined ? [{ value: USUAL, title: "As it comes" }] : []), ...ROLES]}
            value={had[i] ?? USUAL}
            onChange={({ target }) =>
              onChange((now) => {
                const had = Array.isArray(now) ? (now as string[]) : [];
                const all = Array.from({ length: Math.max(had.length, i + 1) }, (_, n) => had[n] ?? usual(n));
                return all.with(i, target.value);
              })
            }
          />
        </Line>
      ))}
    </div>
  );
}
