import { useCallback } from "react";
import { safe } from "../../../engine/values/names.ts";
import type { Look } from "../../../engine/values/readers.ts";
import { Choice } from "../../../ui/choice.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Switch } from "../../../ui/switch.tsx";
import type { How } from "../../files/document.ts";
import { useFormAround, useRead } from "../../form/around.tsx";
import { rowsOf } from "../../form/choice.tsx";
import { Line } from "../../form/line.tsx";
import { inWords } from "../../form/words.ts";
import { Kept } from "../kept.tsx";
import { Template, useKept } from "../template.tsx";
import { isFilled, type Needs, ON, typeOf, type Word } from "./steps.ts";

const TYPED: How = { as: "typed", isTyped: true };
/** As long as a text can be, as schemas/template.schema.json has it. */
const LONGEST = 400;

/**
 * What a row of a list is called in an action. Braces are for values there, and Windows' own names for outputs and microphones have some:
 * then it is said which row it is, and that gives the name.
 */
const calledIn = (list: string, field: string, name: string) =>
  name.includes("{") ? `{${list}.${safe(name)}.${field}}` : name;
/** Whether it is one that `calledIn` made. */
const isRow = (value: Word | undefined, lists: readonly string[]) =>
  typeof value === "string" && lists.some((list) => value.startsWith(`{${list}.`));

interface OneOfListProps {
  lists: readonly string[];
  fits?: (value: Word) => boolean;
  value: string;
  onValue: (value: string, how?: How) => void;
}

/** One of what these lists have now. As long as nobody says what they have, it can be typed. */
function OneOfList({ lists, fits, value, onValue }: OneOfListProps) {
  const { names } = useFormAround();
  const of = lists.join(" ");
  const read = useCallback(
    (look: Look) => {
      const all = of.split(" ").map((list) => {
        const rows = list ? rowsOf(names, list, look) : undefined;
        const field = names.keyOf(names.whole(list)(look));
        return rows?.map(({ value, title }) => ({ value: calledIn(list, field, String(value)), title }));
      });
      return all.some(Boolean) ? all.flatMap((rows) => rows ?? []) : undefined;
    },
    [names, of],
  );
  const rows = useRead(read);
  if (!rows?.length) return <Template value={value} maxLength={LONGEST} onValue={(next) => onValue(next, TYPED)} />;
  // What is chosen and doesn't fit is still called what it is.
  const options = rows.filter((one) => one.value === value || (fits?.(one.value) ?? true));
  // Some can be named by what they are called too.
  if (options.some(({ title }) => title === value) && !options.some((one) => one.value === value))
    options.unshift({ value, title: value });
  return <Choice options={options} value={value} onChange={({ target }) => onValue(target.value)} />;
}

interface Props {
  /** By which the file has it. */
  id: string;
  /** Undefined: whatever is there isn't asked for any more. */
  needs: Needs | undefined;
  /** What it is before somebody says what. */
  start?: Word;
  /** It is only shown. */
  isFixed?: boolean;
  lists?: readonly string[];
  /** Whether one of the lists can be chosen here. The others aren't offered. */
  fits?: (value: Word) => boolean;
  value: Word | undefined;
  onValue: (value: Word | undefined, how?: How) => void;
}

/** One thing that a command needs to know, or that the widget remembers. */
export function WordLine({ id, needs, start, isFixed = false, lists = [], fits, value, onValue }: Props) {
  const isKept = useKept(value);
  const label = inWords(id);
  const isOther = needs && value !== undefined && typeOf(value) !== needs.type;
  if (!needs || (isKept && !isRow(value, lists)) || isOther) {
    const why = needs || isFixed ? "" : ", which is no longer used";
    return (
      <Line label={label} isTall hint={needs?.about}>
        <Kept
          away={needs ? "Choose another" : undefined}
          onAway={isFixed ? undefined : () => onValue(needs && !needs.isOptional ? start : undefined)}
        >
          {isFilled(value) ? `What ${String(value).replace(/[{}]/g, "")} is then` : `“${value}”${why}`}
        </Kept>
      </Line>
    );
  }
  const { type, isOptional, about } = needs;
  if (type === "bool" && isOptional) {
    // Left out is something else than off: a command that turns something over does that then.
    const say = (said: string) => onValue(said === "" ? undefined : said === "on");
    const left = id === ON ? "Toggle" : "Not set";
    return (
      <Line label={id === ON ? "Set to" : label} hint={about}>
        <Choice
          options={[
            { value: "", title: left },
            { value: "on", title: "On" },
            { value: "off", title: "Off" },
          ]}
          value={value === undefined ? "" : value ? "on" : "off"}
          onChange={({ target }) => say(target.value)}
        />
      </Line>
    );
  }
  const hint = [about, isOptional && "Optional."].filter(Boolean).join(" ") || undefined;
  if (type === "bool")
    return (
      <Line label={label} hint={hint}>
        <Switch checked={value === true} onChange={({ target }) => onValue(target.checked)} />
      </Line>
    );
  if (type === "number")
    return (
      <Line label={label} hint={hint}>
        <NumberField
          value={value as number | undefined}
          // One that is needed can't be none.
          onValue={(next) => (next !== undefined || isOptional) && onValue(next, { as: "typed" })}
        />
      </Line>
    );
  const said = (value ?? "") as string;
  const say = (next: string, how?: How) => onValue(next === "" && isOptional ? undefined : next, how);
  return (
    <Line isWide label={label} hint={hint ?? (said === "" && !isOptional ? "Required for this action." : undefined)}>
      {lists.length > 0 ? (
        <OneOfList lists={lists} fits={fits} value={said} onValue={say} />
      ) : (
        <Template value={said} maxLength={LONGEST} onValue={(next) => say(next, TYPED)} />
      )}
    </Line>
  );
}
