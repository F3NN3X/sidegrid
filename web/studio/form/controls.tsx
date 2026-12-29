import { useState } from "react";
import { measureOf, typedOf, untypedOf } from "../../engine/values/format.ts";
import type { NumberSetting, Setting } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { NumberField } from "../../ui/number.tsx";
import { Slider } from "../../ui/slider.tsx";
import { useAround } from "../draw/around.ts";
import type { How, Made } from "../files/document.ts";
import { settled } from "../pick/picture/address.ts";
import { PictureButton } from "../pick/picture/button.tsx";
import { PictureDialog } from "../pick/picture/dialog.tsx";
import { ValueButton } from "../pick/value/button.tsx";
import { useNameOf } from "../pick/value/now.ts";
import { useFormAround } from "./around.tsx";
import styles from "./controls.module.css";
import { Ordered } from "./ordered.tsx";
import type { ListChange } from "./settings.ts";

/** What a control is given: what is chosen, which is the default when nothing is, and how it says that it is something else. */
export interface Control<T, S extends Setting = Setting> {
  setting: S;
  value: T;
  onValue: (value: T | undefined, how?: How) => Made | undefined;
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

/** A number that is held against a value: typed in the unit that value is read in, and kept in the value's own. */
export function MeasuredControl(props: Control<number | undefined, NumberSetting> & { of: string }) {
  const { of, value, onValue } = props;
  const { names, readers } = useFormAround();
  const { units } = useAround() ?? {};
  const { unit, suffix, format, network } = names.info(of);
  const way = { unit: unit ?? suffix, format, network };
  // As long as the field is there it is the same unit, whatever is typed and however the value goes up and down.
  const [measure] = useState(() => {
    const now = readers.once((look) => names.get(names.whole(of)(look), look));
    return units && measureOf(value ?? (typeof now === "number" ? now : undefined), way, units);
  });
  if (of === "") return <small>Choose a value first.</small>;
  if (!units || !measure) return null;
  return (
    <span className={styles.number}>
      <NumberField
        value={value === undefined ? undefined : typedOf(value, way, units, measure)}
        onValue={(next) => onValue(next === undefined ? undefined : untypedOf(next, way, units, measure), DRAGGED)}
      />
      {measure.unit && <span>{measure.unit}</span>}
    </span>
  );
}

const TAKES = ["value", "program"] as const;

export function PictureControl({ setting, value, onValue }: Control<string | undefined>) {
  const { size } = useFormAround();
  return (
    <div className={styles.picture}>
      <PictureButton
        value={value}
        none="None"
        opens={(close) => (
          <PictureDialog
            title={setting.title}
            value={value}
            takes={TAKES}
            size={size}
            onUse={(picture, stop) => settled(picture, onValue(picture), stop)}
            onClose={close}
          />
        )}
      />
      {value && <Button onClick={() => onValue(undefined)}>Remove</Button>}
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
export type Change = (change: ListChange, how?: How) => Made | undefined;
