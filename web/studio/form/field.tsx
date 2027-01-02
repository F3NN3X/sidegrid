import { memo } from "react";
import type { Actions, AnyIcon, Setting } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Text } from "../../ui/field.tsx";
import { Switch } from "../../ui/switch.tsx";
import type { How, Made } from "../files/document.ts";
import { ActionChooser } from "../pick/action/action.tsx";
import { IconChoice } from "../pick/icon/icon.tsx";
import { ValueButton } from "../pick/value/button.tsx";
import { isInRow, OneOf, SomeOf } from "./choice.tsx";
import { MeasuredControl, NumberControl, PictureControl, TYPED, ValuesControl } from "./controls.tsx";
import { Moment } from "./draft.tsx";
import styles from "./field.module.css";
import { Line } from "./line.tsx";
import { ListControl } from "./list.tsx";
import { defaultOf, fits, GONE, type Item, isDefault, type ListChange } from "./settings.ts";

/** What it is now becomes this. Undefined, as the default is of what has none: nothing is chosen any more. Or GONE. */
export type Becomes = (now: unknown) => unknown;

interface Props {
  setting: Setting;
  /** What is chosen, or else the default. The same object as long as it says the same. */
  value: unknown;
  onChange: (setting: Setting, becomes: Becomes, how?: How) => Made | undefined;
}

/** A text can't be longer than this, when nobody says how long. */
const LONGEST = 2000;
/** These have the whole width. */
const TALL: readonly Setting["type"][] = ["list", "values", "picture", "action"];
const isTall = ({ type, ...rest }: Setting) => TALL.includes(type) || ("many" in rest && rest.many === true);
/** These are as wide as each other. */
const isWide = (setting: Setting) =>
  !isTall(setting) &&
  setting.type !== "switch" &&
  setting.type !== "number" &&
  !(setting.type === "choice" && isInRow(setting));

/** One setting. It is drawn again only when it is another, or what is chosen for it. */
export const FormField = memo(function FormField({ setting, value, onChange }: Props) {
  // What doesn't fit says so itself, with its own way back.
  const isChanged = !isDefault(setting, value) && fits(setting, value);
  return (
    <Line
      label={setting.title}
      hint={setting.hint}
      isTall={isTall(setting)}
      isWide={isWide(setting)}
      // A switch goes back by itself.
      onReset={isChanged && setting.type !== "switch" ? () => onChange(setting, () => defaultOf(setting)) : undefined}
    >
      <Control
        setting={setting}
        value={value}
        onValue={(next, how) => onChange(setting, () => next, how)}
        onList={(change, how) => onChange(setting, (now) => (Array.isArray(now) ? change(now) : GONE), how)}
      />
    </Line>
  );
});

interface ControlProps extends Pick<Props, "setting" | "value"> {
  onValue: (value: unknown, how?: How) => Made | undefined;
  onList: (change: ListChange, how?: How) => Made | undefined;
  /** It is a field of an item: what isn't there is none, and no default. */
  isInList?: boolean;
  /** What isn't offered: another item has it. */
  used?: ReadonlySet<unknown>;
}

function Control({ setting, value, onValue, onList, isInList = false, used }: ControlProps) {
  if (!fits(setting, value))
    return (
      <div className={styles.other}>
        <small>This option is incompatible with this version. Choose another or reset it.</small>
        <Button onClick={() => onValue(undefined)}>Reset</Button>
      </div>
    );
  switch (setting.type) {
    case "switch":
      return <Switch checked={value === true} onChange={({ target }) => onValue(target.checked)} />;
    case "number":
      return <NumberControl setting={setting} value={value as number | undefined} {...{ onValue, isInList }} />;
    case "choice":
      if (setting.many) return <SomeOf setting={setting} value={(value ?? []) as string[]} onChange={onList} />;
      return <OneOf {...{ setting, onValue, used }} value={value as string | undefined} />;
    case "text":
      return (
        <Text
          value={String(value ?? "")}
          maxLength={setting.max ?? LONGEST}
          onChange={({ target }) => onValue(target.value, TYPED)}
        />
      );
    case "time":
      return <Moment value={String(value ?? "")} onValue={(next) => onValue(next, TYPED)} />;
    case "icon":
      return (
        <IconChoice
          value={(value ?? "") as AnyIcon}
          none="None"
          onValue={(next, isTyped) => onValue(next, isTyped ? TYPED : undefined)}
        />
      );
    case "picture":
      return <PictureControl setting={setting} value={value as string | undefined} onValue={onValue} />;
    case "action":
      return (
        <ActionChooser
          label={setting.title}
          value={value as Actions | undefined}
          none="Nothing"
          onChange={(change, how) => {
            const next = change(value as Actions | undefined);
            if (next !== GONE) onValue(next, how);
          }}
        />
      );
    case "value": {
      const none = setting.default === "" ? "None" : undefined;
      return (
        <ValueButton
          {...{ none, used }}
          chosen={String(value ?? "")}
          only={setting.only}
          onChoose={(next) => onValue(next)}
        />
      );
    }
    case "values":
      return <ValuesControl setting={setting} value={(value ?? []) as string[]} onChange={onList} />;
    case "list":
      return (
        <ListControl
          setting={setting}
          value={value as Item[]}
          onChange={onList}
          field={(field, item, onField, used) => <ItemField key={field.id} {...{ field, item, onField, used }} />}
        />
      );
    default:
      // Of a newer version: it stays as it is.
      return <small>This can't be changed here.</small>;
  }
}

/**
 * A field of an item. It has no way back of its own: nobody says what the item was before it was the user's. The engine fills in no
 * defaults there, so what isn't in the file is empty.
 */
function ItemField(props: {
  field: Setting;
  item: Item;
  onField: (value: unknown, how?: How) => Made | undefined;
  used?: ReadonlySet<unknown>;
}) {
  const { field, item, onField, used } = props;
  const value = item[field.id];
  if (field.type === "number" && field.of && fits(field, value)) {
    const of = String(item[field.of] ?? "");
    return (
      <Line label={field.title} hint={field.hint}>
        <MeasuredControl key={of} of={of} setting={field} value={value as number | undefined} onValue={onField} />
      </Line>
    );
  }
  return (
    <Line label={field.title} hint={field.hint} isTall={isTall(field)} isWide={isWide(field)}>
      <Control
        isInList
        used={used}
        setting={field}
        value={value}
        onValue={onField}
        onList={(change, how) => {
          const next = change((value ?? []) as unknown[]);
          return next === GONE ? undefined : onField(next, how);
        }}
      />
    </Line>
  );
}
