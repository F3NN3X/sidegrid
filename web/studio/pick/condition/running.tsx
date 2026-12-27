import { type ReactNode, useCallback, useMemo } from "react";
import type { Look } from "../../../engine/values/readers.ts";
import { MenuButton } from "../../../ui/menu.tsx";
import { useFormAround, useRead } from "../../form/around.tsx";
import { isItem } from "../../form/settings.ts";

/** What the program in front is called. */
export const IN_FRONT = "programs.front";
const ALL = "programs";

const textOf = (one: unknown) => (typeof one === "string" && one ? [one] : []);

/** The name of a program: typed in the field, or one of those that run now. The one that was in front last is the first. */
export function Running(props: {
  /** `onBlur`: what it does once it is left. */
  field: (onBlur: () => void) => ReactNode;
  value: string;
  onValue: (name: string) => void;
}) {
  const { field, value, onValue } = props;
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) => {
      const rows = names.get(ALL, look);
      const listed = (Array.isArray(rows) ? rows : []).flatMap((row) => (isItem(row) ? textOf(row.name) : []));
      // A second program of the same name has a number in the list, and none when it is in front.
      const all = new Set(listed.map((name) => name.replace(/ \(\d+\)$/, "")));
      const front = textOf(names.get(IN_FRONT, look));
      for (const name of front) all.delete(name);
      return { front, others: [...all].sort((a, b) => a.localeCompare(b)) };
    },
    [names],
  );
  const { front, others } = useRead(read);
  const items = useMemo(() => {
    const one = (name: string) => ({ id: name, title: name, on: name === value, onChoose: () => onValue(name) });
    const isBoth = front.length > 0 && others.length > 0;
    return [...front.map(one), ...(isBoth ? (["line"] as const) : []), ...others.map(one)];
  }, [front, others, value, onValue]);
  /** What was typed is held against the name to the letter, so it gets the capitals of the one in the list. */
  const spell = () => {
    const listed = [...front, ...others];
    const same = listed.find((name) => name.toLowerCase() === value.trim().toLowerCase());
    if (same !== undefined && !listed.includes(value)) onValue(same);
  };
  return (
    <>
      {field(spell)}
      <MenuButton label="Programs that run now" items={items} disabled={items.length === 0}>
        Running now
      </MenuButton>
    </>
  );
}
