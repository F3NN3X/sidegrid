import { type ReactNode, useCallback, useRef } from "react";
import { type Get, holds } from "../../engine/logic/condition.ts";
import { filled } from "../../engine/logic/filled.ts";
import type { Look } from "../../engine/values/readers.ts";
import type { Setting } from "../../formats/types.ts";
import { Group } from "../../ui/details.tsx";
import type { How, Made } from "../files/document.ts";
import { same } from "../files/parts.ts";
import { useFormAround, useRead } from "./around.tsx";
import { type Becomes, FormField } from "./field.tsx";
import { Fold } from "./fold.tsx";
import { type Chosen, fits, GONE, isDefault, nowOf, put } from "./settings.ts";

/**
 * More than so many are too many to look through: the first ones stay, and the others are folded. So are those that say it of themselves.
 */
const [MANY, FIRST] = [11, 7];

interface Props {
  title?: string;
  /** What this PC remembers by whether the rest of them is folded. */
  id: string;
  settings: readonly Setting[];
  chosen: Chosen | undefined;
  /** Those that something else stands for. They stay as they are. */
  hidden?: readonly string[];
  /**
   * Makes what is chosen something else. It can be done again on what somebody else changed since. `how.as` is there while
   * something is typed or dragged, and says in which setting. The same function as long as it is about the same thing.
   */
  onChange: (change: (chosen: Chosen | undefined) => Chosen | undefined | typeof GONE, how: How) => Made | undefined;
  /** What comes before them. */
  children?: ReactNode;
}

/** Those with a heading of their own, by it, in the order in which each is first there. */
const groupsOf = (settings: readonly Setting[]) =>
  [...new Set(settings.flatMap(({ group }) => group ?? []))].map((group) => ({
    group,
    some: settings.filter((one) => one.group === group),
  }));

/** The ids of those whose `if` doesn't hold now. */
function useHidden(settings: readonly Setting[]): string[] {
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) => {
      const get: Get = (name) => names.get(names.whole(name)(look), look);
      const fill = (text: string) => names.whole(text)(look);
      const isOn = ({ if: when }: Setting) => !when || holds(filled(when, fill, get), get);
      return settings.filter((one) => !isOn(one)).map(({ id }) => id);
    },
    [names, settings],
  );
  return useRead(read);
}

/** Each value the same object as before unless it says something else, so a field is drawn again only for its own. */
function useValues(settings: readonly Setting[], chosen: Chosen | undefined): ReadonlyMap<string, unknown> {
  const last = useRef<ReadonlyMap<string, unknown>>(new Map());
  const now = settings.map((setting): [string, unknown] => {
    const [value, had] = [nowOf(setting, chosen), last.current.get(setting.id)];
    return [setting.id, same(value, had) ? had : value];
  });
  last.current = new Map(now);
  return last.current;
}

/**
 * A form from a list of settings, whoever they belong to. It stands in a FormProvider. A setting that is hidden by its `if` keeps what was
 * chosen, one that is put back to its default leaves the file, and what no setting stands for isn't touched.
 */
export function Form({ title, id, settings, chosen, hidden = [], onChange, children }: Props) {
  const off = useHidden(settings);
  const values = useValues(settings, chosen);
  const change = useCallback(
    (setting: Setting, becomes: Becomes, how?: How) =>
      onChange(
        (now) => {
          const next = becomes(nowOf(setting, now));
          return next === GONE ? GONE : put(now, setting, next);
        },
        { ...how, as: how?.as && `${setting.id} ${how.as}` },
      ),
    [onChange],
  );
  // What doesn't fit is seen in any case: the file isn't saved with it, and only here is its way back.
  const isShown = (one: Setting) =>
    (!off.includes(one.id) && !hidden.includes(one.id)) || !fits(one, values.get(one.id));
  const shown = settings.filter(isShown);
  const alone = shown.filter(({ group }) => !group);
  const usual = alone.filter((one) => !("more" in one && one.more));
  const first = usual.length > MANY ? usual.slice(0, FIRST) : usual;
  const rest = alone.filter((one) => !first.includes(one));
  const field = (setting: Setting) => (
    <FormField key={setting.id} setting={setting} value={values.get(setting.id)} onChange={change} />
  );
  if (shown.length === 0 && !children) return null;
  const changed = rest.filter((one) => !isDefault(one, values.get(one.id))).length;
  return (
    <>
      <Group title={title}>
        {children}
        {first.map(field)}
      </Group>
      {groupsOf(shown).map(({ group, some }) => (
        <Group key={group} title={group}>
          {some.map(field)}
        </Group>
      ))}
      {rest.length > 0 && (
        <Fold id={id} title="More settings" changed={changed}>
          {rest.map(field)}
        </Fold>
      )}
    </>
  );
}
