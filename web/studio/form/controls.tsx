import type { NumberSetting, Setting } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { NumberField } from "../../ui/number.tsx";
import { Slider } from "../../ui/slider.tsx";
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
      {value && <Button onClick={() => onValue(undefined)}>Take it away</Button>}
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
