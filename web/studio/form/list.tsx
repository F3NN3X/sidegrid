import { type ReactNode, useCallback, useMemo } from "react";
import type { Look } from "../../engine/values/readers.ts";
import type { Actions, ListSetting, Setting } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import type { How, Made } from "../files/document.ts";
import { useNameOf } from "../pick/value/now.ts";
import { useFormAround, useRead } from "./around.tsx";
import { rowsOf } from "./choice.tsx";
import type { Change } from "./controls.tsx";
import { Ordered } from "./ordered.tsx";
import {
  changeItem,
  defaultOf,
  fits,
  type Item,
  isEditedIn,
  isItem,
  newItem,
  putField,
  unmeasured,
  usedBy,
} from "./settings.ts";
import { actionInWords } from "./words.ts";

/** What a choice from one of the lists is called, by its field. */
function useTitles({ fields }: ListSetting): Record<string, Record<string, string>> {
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) =>
      Object.fromEntries(
        fields.flatMap((field) => {
          if (field.type !== "choice") return [];
          const all = field.options ?? (field.from ? rowsOf(names, field.from, look) : undefined) ?? [];
          return [[field.id, Object.fromEntries(all.map(({ value, title }) => [String(value), title]))]];
        }),
      ),
    [names, fields],
  );
  return useRead(read);
}

/** What tells an item from the others: its own words first, and behind them what else was chosen for it. */
function useSay(setting: ListSetting) {
  const around = useFormAround();
  const nameOf = useNameOf();
  const titles = useTitles(setting);
  const inWords = ({ id, type, title }: Setting, value: unknown): string => {
    if (type === "choice") return titles[id]?.[String(value)] ?? String(value);
    if (type === "value") return nameOf(String(value));
    if (type === "action") return actionInWords(value as Actions, around);
    return type === "number" ? `${value} ${title.toLowerCase()}` : String(value);
  };
  const of = (item: Item, type: Setting["type"], isUsual = false) =>
    setting.fields.flatMap((field) => {
      const value = field.type === type && fits(field, item[field.id]) ? (item[field.id] ?? "") : "";
      // The first word of a choice that nobody made tells nothing apart.
      const isSaid = type !== "choice" || (value === defaultOf(field)) === isUsual;
      return value === "" || !isSaid ? [] : [inWords(field, value)];
    });
  return (one: unknown, at: number) => {
    const item = isItem(one) ? one : {};
    const all = [...of(item, "text"), ...of(item, "value"), ...of(item, "choice"), ...of(item, "action")];
    // A number nobody chose says nothing of one that has other fields for that.
    const isNumbers = !setting.fields.some(({ type }) => type === "text" || type === "value" || type === "action");
    const [title = String(at + 1), about] =
      all.length > 0 ? all : [...of(item, "choice", true), ...(isNumbers ? of(item, "number") : [])];
    return { title, about };
  };
}

interface Props {
  setting: ListSetting;
  value: readonly Item[];
  onChange: Change;
  /** Draws one field of an item. `used`: what the other items have there, when none of it can be there twice. */
  field: (
    field: Setting,
    item: Item,
    onValue: (value: unknown, how?: How) => Made | undefined,
    used?: ReadonlySet<unknown>,
  ) => ReactNode;
}

/** A list the user fills in: each item is a line, and a press on it opens its fields. */
export function ListControl({ setting, value, onChange, field }: Props) {
  const say = useSay(setting);
  const isChanged = useMemo(() => isEditedIn(setting), [setting]);
  const { names } = useFormAround();
  const unitOf = (value: unknown) => names.info(String(value ?? "")).unit;
  /** A number stays with another value of the same unit. */
  const changed = (one: Item, own: Setting, next: unknown) => {
    const now = putField(one, own, next);
    return own.type === "value" && unitOf(one[own.id]) !== unitOf(next) ? unmeasured(setting, now, own) : now;
  };
  return (
    <Ordered
      label={setting.title}
      items={value}
      say={say}
      isChanged={isChanged}
      onChange={onChange}
      inside={(one, at) => {
        if (!isItem(one))
          return <small>This is of another version, and can't be changed here. It is kept until you remove it.</small>;
        return setting.fields.map((own) =>
          field(
            own,
            one,
            (next, how) =>
              onChange(changeItem(one, at, changed(one, own, next)), {
                ...how,
                as: how?.as && `${at} ${own.id} ${how.as}`,
              }),
            usedBy(setting, value, at, own),
          ),
        );
      }}
    >
      {(open) =>
        value.length < (setting.max ?? 100) && (
          <Button
            icon="plus"
            onClick={() => {
              onChange((list) => [...list, newItem(setting)]);
              open();
            }}
          >
            Add
          </Button>
        )
      }
    </Ordered>
  );
}
