import { useRef } from "react";
import { chosen, unchosen } from "../../../engine/values/format.ts";
import type { Info } from "../../../engine/values/reading.ts";
import type { AnyIcon, Island, IslandValue } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Text } from "../../../ui/field.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Slider } from "../../../ui/slider.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { useAround } from "../../draw/around.ts";
import { put } from "../../files/fields.ts";
import { useFormAround } from "../../form/around.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { Ordered } from "../../form/ordered.tsx";
import { changeItem } from "../../form/settings.ts";
import { say } from "../../frame/messages.tsx";
import { IconChoice } from "../../pick/icon/icon.tsx";
import { ValueButton } from "../../pick/value/button.tsx";
import { type Bounds, hasAny, levelsOf, setLevel } from "../../pick/value/levels.ts";
import { useNameOf } from "../../pick/value/now.ts";
import { Ticks } from "../alerts/ticks.tsx";
import {
  addValue,
  FIRST,
  isUsual,
  MOST_VALUES,
  onValues,
  setIdle,
  setOne,
  setWord,
  type Word,
  wordsOf,
} from "./changes.ts";
import styles from "./island.module.css";
import type { Fields } from "./island.tsx";

const KINDS = [
  { value: "list", title: "Something to read" },
  { value: "line", title: "A line" },
  { value: "hidden", title: "Nothing" },
] as const;
const WORDS: { id: Exclude<Word, "values">; title: string }[] = [
  { id: "time", title: "Time" },
  { id: "date", title: "Date" },
  { id: "next", title: "Next appointment" },
];
const LEVELS = [
  { key: "warning", title: "Warning from" },
  { key: "danger", title: "Danger from" },
] as const;
/** As long as the name of a value can be here. */
const LONGEST = 12;
const USUAL = "";

/** What it shows while nothing happens. */
export function IdlePart({ island, onIsland }: Fields) {
  const words = wordsOf(island);
  /** The list there was before somebody looked at a line: its values aren't in the file then. */
  const before = useRef<Pick<Island, "idle" | "values">>(undefined);
  const { values = [], every = FIRST.every, showSeconds, clock } = island;
  const nameOf = useNameOf();
  const hasClock = words?.includes("time") === true || (island.rules?.length ?? 0) > 0;
  const turns = (next: number) => onIsland(setOne("every", next), { as: "every" });
  return (
    <>
      <div className={styles.fields}>
        <Line isTall label="It shows">
          <Segments
            options={KINDS}
            value={words ? "list" : (island.idle as "line" | "hidden")}
            onValue={(next) => {
              if (words) before.current = { idle: island.idle, values: island.values };
              onIsland(setIdle(next, before.current));
            }}
          />
        </Line>
        {words && (
          <>
            <Ticks
              label="What there is to read"
              items={WORDS}
              chosen={words.filter((word) => word !== "values")}
              keepsOne={!words.includes("values")}
              onChange={(next) => {
                const other = WORDS.find(({ id }) => next.includes(id) !== words.includes(id));
                if (other) onIsland(setWord(other.id, next.includes(other.id)));
              }}
            />
            <Line isTall label="Values" hint={values.length === 0 ? "Up to three, such as a temperature." : undefined}>
              <Ordered
                label="Values"
                items={values}
                nameOf={(item) => (item as IslandValue).value}
                say={(item) => {
                  const { value, label } = item as IslandValue;
                  return { title: label ?? nameOf(value), about: label && nameOf(value) };
                }}
                onChange={(change) => onIsland(onValues(change))}
                inside={(item, at) => (
                  <ValueFields
                    value={item as IslandValue}
                    onValue={(next, as) =>
                      onIsland(onValues(changeItem(item, at, next)), as ? { as: `value ${as}` } : undefined)
                    }
                  />
                )}
              >
                {() =>
                  values.length < MOST_VALUES && (
                    <ValueButton
                      label="Add a value"
                      chosen=""
                      onChoose={(value) => {
                        if (values.some((one) => one.value === value)) say(`${nameOf(value)} is there already.`);
                        else onIsland(addValue(value));
                      }}
                    />
                  )
                }
              </Ordered>
            </Line>
          </>
        )}
      </div>
      {(words || hasClock) && (
        <Fold
          id="island.idle"
          title="Taking turns, and the clock"
          changed={(["every", "showSeconds", "clock"] as const).filter((key) => !isUsual(island, key)).length}
        >
          {words && (
            <Line
              label="Each in turn beside the time, for"
              hint="0: side by side."
              onReset={every === 0 ? undefined : () => turns(0)}
            >
              <Slider value={every} max={60} unit="s" onDrag={turns} onValue={turns} />
            </Line>
          )}
          <Line isWide label="Seconds in the clock">
            <Choice
              options={[
                { value: USUAL, title: "As in Settings" },
                { value: "true", title: "Yes" },
                { value: "false", title: "No" },
              ]}
              value={showSeconds === undefined ? USUAL : String(showSeconds)}
              onChange={({ target }) =>
                onIsland(setOne("showSeconds", target.value === USUAL ? undefined : target.value === "true"))
              }
            />
          </Line>
          <Line isWide label="Hours of the clock">
            <Choice
              options={[
                { value: USUAL, title: "As in Settings" },
                { value: "24", title: "24 hours" },
                { value: "12", title: "12 hours" },
              ]}
              value={clock ?? USUAL}
              onChange={({ target }) => onIsland(setOne("clock", (target.value || undefined) as Island["clock"]))}
            />
          </Line>
        </Fold>
      )}
    </>
  );
}

/** One of the values: its name or an icon, and from where on it has a colour. */
function ValueFields({
  value: item,
  onValue,
}: {
  value: IslandValue;
  onValue: (next: IslandValue, as?: string) => void;
}) {
  const { value, label, icon, levels: own } = item;
  const { names } = useFormAround();
  const { units } = useAround() ?? {};
  const info = names.info(value) as Info;
  const isNumber = (info.type ?? "number") === "number";
  const { unit = "", network } = info;
  const change = own === undefined ? {} : { levels: own };
  const levels = levelsOf(info, change);
  // It is typed in the unit that is read everywhere else, and is in the file in the value's own.
  const round = (one: number, digits: number) => Number(one.toFixed(digits));
  const shown = (one: number | undefined) =>
    one === undefined || !units ? one : round(chosen(one, unit, units, network)[0], 2);
  const kept = (one: number | undefined) =>
    one === undefined || !units ? one : round(unchosen(one, unit, units, network), 6);
  const set = <K extends keyof Bounds>(key: K, next: Bounds[K] | undefined, as?: string) =>
    onValue({ ...item, levels: setLevel(info, change, key, next).levels as IslandValue["levels"] }, as);
  return (
    <>
      <Line
        isWide
        label="Name"
        onReset={label === undefined ? undefined : () => onValue(put(item, "label", undefined))}
      >
        <Text
          value={label ?? ""}
          placeholder={info.label}
          maxLength={LONGEST}
          disabled={icon !== undefined}
          onChange={({ target }) => onValue(put(item, "label", target.value || undefined), "label")}
        />
      </Line>
      <Line isWide label="Icon in place of the name">
        <IconChoice
          value={icon ?? ""}
          none="None"
          letters={label ?? info.label ?? value}
          onValue={(next, isTyped) =>
            onValue(put(item, "icon", (next || undefined) as AnyIcon | undefined), isTyped ? "icon" : undefined)
          }
        />
      </Line>
      {isNumber && (
        <>
          {LEVELS.map(({ key, title }) => (
            <Line key={key} label={title}>
              <NumberField
                value={shown(levels?.[key])}
                placeholder={levels ? "Never" : "By itself"}
                onValue={(next) => set(key, kept(next), key)}
              />
            </Line>
          ))}
          <Line
            label="Low is what's bad"
            onReset={own === undefined ? undefined : () => onValue(put(item, "levels", undefined))}
          >
            <Switch
              checked={levels?.low === true}
              disabled={!hasAny(levels)}
              onChange={({ target }) => set("low", target.checked || undefined)}
            />
          </Line>
        </>
      )}
    </>
  );
}
