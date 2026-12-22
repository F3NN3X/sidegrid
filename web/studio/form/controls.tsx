import type { NumberSetting, Setting } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { NumberField } from "../../ui/number.tsx";
import { Slider } from "../../ui/slider.tsx";
import type { How } from "../files/document.ts";
import { ValueButton } from "../pick/value/button.tsx";
import { useNameOf } from "../pick/value/now.ts";
import styles from "./controls.module.css";
import { Draft } from "./draft.tsx";
import { Ordered } from "./ordered.tsx";
import type { ListChange } from "./settings.ts";
import { isPicture, pictureInWords } from "./words.ts";

/** What a control is given: what is chosen, which is the default when nothing is, and how it says that it is something else. */
export interface Control<T, S extends Setting = Setting> {
  setting: S;
  value: T;
  onValue: (value: T | undefined, how?: How) => void;
}

/** With so many steps between its ends a number is about right with a slider. */
const STEPS = 100;

/** Those that come right after each other are one step to undo. Whoever has the control says in front of it where that is. */
export const TYPED: How = { as: "typed", isTyped: true };
const DRAGGED: How = { as: "dragged" };

/** Undefined: there is none, and in a list there can be none again. So it is no slider there, which always has one. */
export function NumberControl(props: Control<number | undefined, NumberSetting> & { isInList: boolean }) {
  const { setting, value, onValue, isInList } = props;
  const { min, max, step = 1, unit } = setting;
  const drag = (next: number | undefined) => onValue(next, DRAGGED);
  if (!isInList && value !== undefined && min !== undefined && max !== undefined && (max - min) / step <= STEPS)
    return <Slider {...{ value, min, max, step, unit }} onDrag={drag} onValue={drag} />;
  return (
    <span className={styles.number}>
      <NumberField {...{ value, min, max, step }} onValue={drag} />
      {unit && <span>{unit}</span>}
    </span>
  );
}

export function PictureControl({ value, onValue }: Control<string | undefined>) {
  const nameOf = useNameOf();
  const wrong = (typed: string) =>
    typed === "" || isPicture(typed) ? undefined : "This is an https address, or mine/ and the name of a file.";
  return (
    <div className={styles.picture}>
      {value && (
        <p>
          <span>{pictureInWords(value, nameOf)}</span>
          <Button onClick={() => onValue(undefined)}>Take it away</Button>
        </p>
      )}
      <Draft
        value={value ?? ""}
        wrong={wrong}
        maxLength={500}
        placeholder="https://… or mine/…"
        onValue={(next) => onValue(next, TYPED)}
      />
    </div>
  );
}

export function ValuesControl({ setting, value, onChange }: { setting: Setting; value: string[]; onChange: Change }) {
  const nameOf = useNameOf();
  const max = "max" in setting ? (setting.max ?? 60) : 60;
  return (
    <Ordered
      label={setting.title}
      items={value}
      say={(one) => ({ title: nameOf(one as string), about: one as string })}
      onChange={onChange}
    >
      {() =>
        value.length < max && (
          <ValueButton label="Add a value" chosen="" onChoose={(one) => onChange((list) => [...list, one])} />
        )
      }
    </Ordered>
  );
}

/** A change to a list, which finds its place again in a newer one. */
export type Change = (change: ListChange, how?: How) => void;
