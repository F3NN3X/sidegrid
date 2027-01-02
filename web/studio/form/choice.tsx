import { useCallback } from "react";
import type { Names } from "../../engine/values/names.ts";
import type { Look } from "../../engine/values/readers.ts";
import type { ChoiceSetting } from "../../formats/types.ts";
import { Choice } from "../../ui/choice.tsx";
import { Segments } from "../../ui/segments.tsx";
import { Tick } from "../../ui/switch.tsx";
import { useFormAround, useRead } from "./around.tsx";
import styles from "./choice.module.css";
import type { ListChange } from "./settings.ts";

type Scalar = string | number;
interface Option {
  value: Scalar;
  title: string;
}

const AUTO = "auto";
/** So few letters in all have room beside each other. */
const [FEW, LETTERS] = [3, 14];
const areShort = (options: readonly Option[]) =>
  options.length <= FEW && options.reduce((sum, { title }) => sum + title.length, 0) <= LETTERS;

/** Whether its options stand beside each other, whatever is chosen. They take the room they need then, and not that of a field. */
export const isInRow = ({ many, from, auto, options, default: usual }: ChoiceSetting): boolean =>
  !many && !from && !auto && options !== undefined && areShort(options) && options.some(({ value }) => value === usual);

/** What a row of a list is called. */
function titleOf(row: Record<string, unknown>, key: Scalar): string {
  const name = [row.name, row.title, row.label].find((one) => typeof one === "string" && one !== "");
  return String(name ?? key);
}

/** The rows of a list as something to choose from. Undefined: nobody has said yet which there are. */
export function rowsOf(names: Names, from: string, look: Look): Option[] | undefined {
  const list = names.whole(from)(look);
  const key = names.keyOf(list);
  const all = names.get(list, look);
  if (!Array.isArray(all)) return undefined;
  const found = all.flatMap((row): (Option & { group: unknown })[] => {
    const value = row?.[key];
    const isOne = typeof value === "string" || typeof value === "number";
    return isOne ? [{ value, title: titleOf(row, value), group: row.group }] : [];
  });
  const times = new Map<string, number>();
  for (const { title } of found) times.set(title, (times.get(title) ?? 0) + 1);
  // Two of one name are told apart by the group they are in.
  return found.map(({ value, title, group }) => {
    const isNamed = typeof group === "string" && group !== "" && (times.get(title) ?? 0) > 1;
    return { value, title: isNamed ? `${title} (${group})` : title };
  });
}

/** Those a choice takes its options from. `isKnown`: somebody has said which there are. `now`: the one that Auto is. */
function useRows({ from, auto }: ChoiceSetting): { rows: Option[]; now?: string; isKnown: boolean } {
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) => {
      if (from === undefined) return { rows: [], isKnown: true };
      const rows = rowsOf(names, from, look);
      const own = typeof auto === "string" ? names.get(names.whole(auto)(look), look) : undefined;
      return { rows: rows ?? [], now: rows?.find(({ value }) => value === own)?.title, isKnown: rows !== undefined };
    },
    [names, from, auto],
  );
  return useRead(read);
}

/** What there is to choose from. What is chosen and isn't there stays among them as long as nobody has said that it is gone. */
function useOptions(setting: ChoiceSetting, chosen: Scalar[]): Option[] {
  const { rows, now, isKnown } = useRows(setting);
  const { auto, options = [], default: usual } = setting;
  const all: Option[] = [...options, ...rows];
  const has = (value: Scalar) => all.some((one) => one.value === value);
  if (auto && !has(AUTO)) all.unshift({ value: AUTO, title: now ? `Auto, now ${now}` : "Auto" });
  if (!setting.many && !Array.isArray(usual) && !has(usual))
    all.unshift({ value: usual, title: usual === "" ? "None" : String(usual) });
  if (!isKnown) for (const value of chosen) if (!has(value)) all.push({ value, title: String(value) });
  return all;
}

/** What a value says of what there is to choose from. */
function useSays(name: string | undefined): string | undefined {
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) => {
      const now = name === undefined ? undefined : names.get(names.whole(name)(look), look);
      return typeof now === "string" && now !== "" ? now : undefined;
    },
    [names, name],
  );
  return useRead(read);
}

/** One of several: beside each other when they are few and short, and otherwise from a list. */
export function OneOf(props: {
  setting: ChoiceSetting;
  value?: Scalar;
  onValue: (value: Scalar) => void;
  used?: ReadonlySet<unknown>;
}) {
  const { setting, value = "", onValue, used } = props;
  const all = useOptions(setting, value === "" ? [] : [value]);
  const options = used ? all.filter((one) => one.value === value || !used.has(one.value)) : all;
  const shown = options.map((one) => ({ value: String(one.value), title: one.title }));
  const choose = (text: string) => onValue(options.find((one) => String(one.value) === text)?.value ?? text);
  if (areShort(options) && setting.options && options.some((one) => one.value === value))
    return <Segments options={shown} value={String(value)} onValue={choose} />;
  return <Choice options={shown} value={String(value)} onChange={({ target }) => choose(target.value)} />;
}

/** Any number of them, in the order they are chosen in. */
export function SomeOf(props: { setting: ChoiceSetting; value: Scalar[]; onChange: (change: ListChange) => void }) {
  const { setting, value, onChange } = props;
  const options = useOptions(setting, value);
  const says = useSays(setting.says);
  const isFull = setting.most !== undefined && value.length >= setting.most;
  const gone = value.filter((one) => !options.some((option) => option.value === one));
  const tick = (one: Scalar, isOn: boolean) =>
    onChange((now) => {
      const others = now.filter((other) => other !== one);
      return isOn ? [...others, one] : others;
    });
  const all = [
    ...options,
    ...gone.map((one) => ({ value: one, title: `${one} is unavailable. Choose another option.` })),
  ];
  return (
    <div className={styles.ticks}>
      {all.map((one) => (
        <Tick
          key={String(one.value)}
          checked={value.includes(one.value)}
          disabled={isFull && !value.includes(one.value)}
          onChange={({ target }) => tick(one.value, target.checked)}
        >
          {one.title}
        </Tick>
      ))}
      {all.length === 0 && !says && <small>No options available.</small>}
      {isFull && <small>No more than {setting.most} can be chosen.</small>}
      {says && <small role="status">{says}</small>}
    </div>
  );
}
