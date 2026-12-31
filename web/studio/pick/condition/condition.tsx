import {
  createContext,
  type ReactNode,
  type RefObject,
  useCallback,
  useContext,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Get } from "../../../engine/logic/condition.ts";
import { filled } from "../../../engine/logic/filled.ts";
import { chosen, joined, unchosen } from "../../../engine/values/format.ts";
import type { Names } from "../../../engine/values/names.ts";
import type { Look } from "../../../engine/values/readers.ts";
import { manner, reading } from "../../../engine/values/reading.ts";
import type { Bound, Comparison, Condition, ConditionScalar } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Dot, type State } from "../../../ui/dot.tsx";
import { NoField, useFieldGroup } from "../../../ui/field.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { useAround } from "../../draw/around.ts";
import type { How } from "../../files/document.ts";
import { useFormAround, useRead } from "../../form/around.tsx";
import { useKeys } from "../../form/ordered.tsx";
import { changeItem, GONE, isItem, removeItem } from "../../form/settings.ts";
import { inApp } from "../../frame/app.ts";
import { GoneValue } from "../gone.tsx";
import { Kept } from "../kept.tsx";
import { Template, useKept } from "../template.tsx";
import { ValueButton } from "../value/button.tsx";
import { useNameOf } from "../value/now.ts";
import styles from "./condition.module.css";
import { IN_FRONT, Running } from "./running.tsx";
import {
  type Ask,
  about,
  ask,
  asked,
  asksOf,
  first,
  grouped,
  groupOf,
  inWords,
  type Now,
  nowOf,
  overNow,
  type Sort,
  sortOf,
  type Tell,
  type Way,
  wordsOf,
} from "./sentence.ts";

/** Undefined: there is none any more. */
export type Change = (now: Condition | undefined) => Condition | undefined | typeof GONE;
type OnChange = (change: Change, how?: How) => void;

/**
 * For what always has a condition: taken away, it stays in the file until there is another one. `write`: how another is put in, when more
 * changes with it.
 */
export function useNeeded<T extends { when?: Condition }>(
  of: T,
  onChange: (next: (now: T) => T | undefined, how?: How) => void,
  write: (now: T, when: Condition) => T | undefined = (now, when) => ({ ...now, when }),
) {
  const [isAway, setAway] = useState(false);
  const set: OnChange = (next, how) => {
    if (!isAway && next(of.when) === undefined) return setAway(true);
    setAway(false);
    onChange(
      (now) => {
        const when = next(isAway ? undefined : now.when);
        return when === GONE || when === undefined ? undefined : write(now, when);
      },
      how && { ...how, as: how.as && `when ${how.as}` },
    );
  };
  return { isAway, set, keep: () => setAway(false) };
}

const TYPED: How = { as: "typed", isTyped: true };
const LONGEST = 200;

const NOW: Record<Now, { state: State; words: string }> = {
  yes: { state: "ok", words: "True now" },
  no: { state: "none", words: "Not true now" },
  unknown: { state: "none", words: "Unknown" },
};
/** Of something in a list there is one for each: none of them is the one that is told here. */
const OF_EACH = { state: "none", words: "Varies by list item" } as const;
const isOfEach = (condition: Condition) => /"!?(item\.|n")|\{item\.|\{n\}/.test(JSON.stringify(condition));

/** Whether it is true now, by the live values. */
function Truth({ condition, of }: { condition: Condition; of?: string }) {
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) => {
      const get: Get = (name) => names.get(names.whole(name)(look), look);
      const fill = (text: string) => names.whole(text)(look);
      try {
        return nowOf(filled(condition, fill, get), get);
      } catch {
        // Of a newer version, in a form that can't even be looked through.
        return "unknown";
      }
    },
    [names, condition],
  );
  const now = useRead(read);
  const { state, words } = now === "unknown" && isOfEach(condition) ? OF_EACH : NOW[now];
  return (
    <small className={styles.now}>
      <Dot state={state} />
      {of ? `${of}: ${words.charAt(0).toLowerCase()}${words.slice(1)}` : words}
    </small>
  );
}

/** What has only a unit is a number. */
const typeOf = (names: Names, value: string) => {
  const { type, unit } = names.info(value);
  return type ?? (unit && "number");
};

/** The number a value is held against at first when nobody has said what it is. In a form that waits for one it is UNCHOSEN. */
export const Unread = createContext(0);

const firstOf = (value: string, tell: Tell) => first(value, tell.sort(value), tell.over(value));

/** What is known of each value a condition can be about. */
export function useTell(): Tell {
  const { names, readers } = useFormAround();
  const nameOf = useNameOf();
  const { units } = useAround() ?? {};
  const unread = useContext(Unread);
  return useMemo(() => {
    const now = (value: string) => readers.once((look) => names.get(names.whole(value)(look), look));
    return {
      name: nameOf,
      // What nobody describes, such as a setting, is of the type that it is now.
      sort: (value) => sortOf(typeOf(names, value), now(value)),
      over: (value) => overNow(names.info(value).unit, now(value), unread),
      word(value, word) {
        if (typeof word === "string" && word.includes("{")) return `what ${word.replace(/[{}]/g, "")} says`;
        const option = names.option(value, word);
        if (option) return option;
        if (word === "") return "empty";
        if (Number.isNaN(word)) return "a number that isn't chosen yet";
        if (!units) return String(word);
        const how = manner(names.info(value));
        const { text, unit } = reading(word, how, { ends: {}, around: { low: 0, high: 1 } }, units, Date.now());
        return joined([text, unit]);
      },
    };
  }, [names, nameOf, readers, units, unread]);
}

const useSortOf = (value: string): Sort => {
  const { names } = useFormAround();
  const type = typeOf(names, value);
  return useRead(
    useCallback((look: Look) => sortOf(type, names.get(names.whole(value)(look), look)), [names, type, value]),
  );
};

/** One that was changed in its place is still the same one, whatever is in it now. */
const IN_PLACE = { isChanged: () => true };

/** Gives the focus to what `find` finds after the next drawing, for when what has it goes away. Called with a place, it does. */
function useFocusAfter(find: (at: number) => HTMLElement | null | undefined) {
  const next = useRef<number>(undefined);
  useLayoutEffect(() => {
    const at = next.current;
    next.current = undefined;
    if (at !== undefined) find(at)?.focus();
  });
  return (at: number) => {
    next.current = at;
  };
}

/** What a number became in another unit. One that is the same there stays as it was written. */
const tidy = (now: number, before: number, digits: number) => (now === before ? now : Number(now.toFixed(digits)));

const numberIn = (text: string) => Number(text.replace(",", "."));

/** A word or a number that a value is held against, of the kind that is there already. */
function Against(props: {
  of: string;
  value: ConditionScalar;
  tell: Tell;
  onValue: (v: ConditionScalar, h?: How) => void;
}) {
  const { of, value, tell, onValue } = props;
  const { names } = useFormAround();
  const { map = {}, states = {}, unit = "", network } = names.info(of);
  const { units } = useAround() ?? {};
  const isKept = useKept(value);
  if (isKept) return <span>{tell.word(of, value)}</span>;
  const options = names.options(of);
  if (options) {
    const at = options.findIndex((one) => one.value === value);
    // One that isn't among them stays until another is chosen.
    const odd = at < 0 ? [{ value: "-1", title: value === "" ? "Choose one" : tell.word(of, value) }] : [];
    return (
      <Choice
        aria-label="Text"
        options={[...odd, ...options.map(({ title }, i) => ({ value: String(i), title }))]}
        value={String(at)}
        onChange={({ target }) => {
          const next = options[Number(target.value)];
          if (next) onValue(next.value);
        }}
      />
    );
  }
  if (typeof value === "number") {
    // It is typed in the unit that is read everywhere else, and is in the file in the value's own.
    const shown = Number.isNaN(value)
      ? undefined
      : units
        ? tidy(chosen(value, unit, units, network)[0], value, 2)
        : value;
    const put = (next: number | undefined) =>
      next !== undefined &&
      onValue(units ? tidy(unchosen(next, unit, units, network), next, 6) : next, { as: "typed" });
    /** The first number counts while it is typed: what waits for it is there before the field is left. */
    const type = (text: string) => text.trim() !== "" && !Number.isNaN(numberIn(text)) && put(numberIn(text));
    return (
      <span className={styles.number}>
        <NumberField
          aria-label="Number"
          value={shown}
          onInput={shown === undefined ? ({ currentTarget }) => type(currentTarget.value) : undefined}
          onValue={put}
        />
        <Unit of={of} value={value} shown={shown} tell={tell} />
      </span>
    );
  }
  if (typeof value === "boolean")
    return (
      <Choice
        aria-label="On or off"
        options={[
          { value: "true", title: "On" },
          { value: "false", title: "Off" },
        ]}
        value={String(value)}
        onChange={({ target }) => onValue(target.value === "true")}
      />
    );
  const words = [...new Set([...Object.keys(map), ...Object.keys(states)])];
  if (words.length === 0) {
    const field = (onBlur?: () => void) => (
      <Template {...{ value, onBlur }} aria-label="Text" maxLength={LONGEST} onValue={(next) => onValue(next, TYPED)} />
    );
    return of === IN_FRONT ? <Running field={field} value={value} onValue={onValue} /> : field();
  }
  const all = [...(words.includes(value) ? [] : [value]), ...words];
  return (
    <Choice
      aria-label="Text"
      options={all.map((word) => ({ value: word, title: word === "" ? "Choose one" : tell.word(of, word) }))}
      value={value}
      onChange={({ target }) => onValue(target.value)}
    />
  );
}

/** The unit behind a number. Where people would read it otherwise, such as 8 GB, it says that. */
function Unit({ of, value, shown, tell }: { of: string; value: number; shown: number | undefined; tell: Tell }) {
  const { names } = useFormAround();
  const { unit, suffix, network } = names.info(of);
  const { units } = useAround() ?? {};
  const own = unit && units ? chosen(value, unit, units, network)[1] : (unit ?? suffix);
  if (!own) return null;
  if (shown === undefined) return <small>{own}</small>;
  const said = tell.word(of, value);
  return <small>{Number.parseFloat(said.replaceAll(",", "")) === shown ? own : `${own}, ${said}`}</small>;
}

/** An end that a number is held against: a number, or another value. */
function End(props: { of: string; bound: Bound; tell: Tell; onValue: (bound: Bound, how?: How) => void }) {
  const { of, bound, tell, onValue } = props;
  const box = useRef<HTMLSpanElement>(null);
  const focusAfter = useFocusAfter(() => box.current?.querySelector<HTMLElement>("input, button"));
  /** It is the other kind now, and what was pressed is gone. */
  const change = (next: Bound) => {
    focusAfter(0);
    onValue(next);
  };
  return (
    <span ref={box} className={styles.end}>
      {typeof bound === "number" ? (
        <>
          <Against of={of} value={bound} tell={tell} onValue={(next, how) => onValue(next as number, how)} />
          <ValueButton label="Or a value" chosen="" only={["number"]} onChoose={change} />
        </>
      ) : (
        <>
          <span className={styles.value}>
            <ValueButton chosen={bound} only={["number"]} onChoose={onValue} />
          </span>
          <Button onClick={() => change(0)}>A number</Button>
        </>
      )}
    </span>
  );
}

/** One or several words. With several each can be taken away. */
function Words(props: {
  of: string;
  sort: Sort;
  value: ConditionScalar | readonly ConditionScalar[];
  tell: Tell;
  isNot: boolean;
  onValue: (value: ConditionScalar | readonly ConditionScalar[], how?: How) => void;
}) {
  const { of, sort, value, tell, isNot, onValue } = props;
  const isList = Array.isArray(value);
  const all: readonly ConditionScalar[] = isList ? value : [value as ConditionScalar];
  const last = all[all.length - 1];
  const { names } = useFormAround();
  const others = names.options(of)?.filter((one) => !all.includes(one.value));
  const start = others?.[0]
    ? others[0].value
    : typeof last === "number"
      ? 0
      : sort === "number"
        ? 0
        : typeof last === "boolean"
          ? !last
          : "";
  const { keys } = useKeys(all, IN_PLACE);
  const away = useRef<(HTMLButtonElement | null)[]>([]);
  const more = useRef<HTMLButtonElement>(null);
  // Of one alone there is nothing to take away.
  const focusAfter = useFocusAfter((at) => away.current[Math.min(at, all.length - 1)] ?? more.current);
  return (
    <>
      {all.map((one, i) => (
        <span key={keys[i]} className={styles.word}>
          {i > 0 && <small>{isNot ? "nor" : "or"}</small>}
          <Against
            of={of}
            value={one}
            tell={tell}
            onValue={(next, how) =>
              onValue(isList ? all.with(i, next) : next, { ...how, as: how?.as && `${i} ${how.as}` })
            }
          />
          {all.length > 1 && (
            <Button
              ref={(button) => {
                away.current[i] = button;
              }}
              kind="bare"
              icon="close"
              tip="Remove condition"
              aria-label={`Remove ${tell.word(of, one)}`}
              onClick={() => {
                focusAfter(i);
                onValue(all.toSpliced(i, 1));
              }}
            />
          )}
        </span>
      ))}
      <Button ref={more} onClick={() => onValue([...all, start])}>
        {isNot ? "Nor" : "Or"}
      </Button>
    </>
  );
}

interface PartProps {
  condition: Condition;
  tell: Tell;
  isMoment: boolean;
  onChange: OnChange;
}

function Sentence({ condition, tell, isMoment, onChange }: PartProps) {
  const { value, ask: own } = asked(condition) as { value: string; ask: Ask };
  const sort = useSortOf(value);
  const { names } = useFormAround();
  const { is, not, above, below, has } = (isItem(condition) ? condition : {}) as Partial<Comparison>;
  /** Only in a sentence that still asks this: it can be gone by then, or ask something else. */
  const put = (field: keyof Comparison) => (next: unknown, how?: How) =>
    onChange(
      (now) =>
        isItem(now) && (now as Partial<Comparison>)[field] !== undefined
          ? ({ ...(now as Comparison), [field]: next } as Condition)
          : GONE,
      { ...how, as: how?.as && `${field} ${how.as}` },
    );
  const offered = asksOf(sort, isMoment);
  // What is asked now stays among them, whatever the value is by now.
  const all = offered.includes(own) ? offered : [own, ...offered];
  return (
    <div className={styles.sentence}>
      <span className={styles.value}>
        <ValueButton
          chosen={value}
          onChoose={(next) =>
            next !== value &&
            onChange((now) => (now === undefined ? GONE : about(now, next, sort, tell.sort(next), tell.over(next))))
          }
        />
      </span>
      <Choice
        className={styles.ask}
        aria-label="Condition"
        options={all.map((one) => ({ value: one, title: wordsOf(one, sort) }))}
        value={own}
        onChange={({ target }) =>
          onChange((now) => (now === undefined ? GONE : ask(value, target.value as Ask, sort, now, tell.over(value))))
        }
      />
      {above !== undefined && <End of={value} bound={above} tell={tell} onValue={put("above")} />}
      {own === "between" && <span>and</span>}
      {below !== undefined && <End of={value} bound={below} tell={tell} onValue={put("below")} />}
      {is !== undefined && <Words {...{ of: value, sort, tell }} value={is} isNot={false} onValue={put("is")} />}
      {not !== undefined && <Words {...{ of: value, sort, tell }} value={not} isNot onValue={put("not")} />}
      {/* In a browser that is the one in front itself, and another PC isn't told. */}
      {inApp && value === IN_FRONT && has === undefined && (
        <small className={styles.hint}>Switch to the program to move it to the top of this list.</small>
      )}
      {has !== undefined && (
        <span className={styles.text}>
          {names.options(value) ? (
            <Against of={value} value={has} tell={tell} onValue={put("has")} />
          ) : (
            <Template
              aria-label="Text"
              value={String(has)}
              maxLength={LONGEST}
              onValue={(next) => put("has")(next, TYPED)}
            />
          )}
        </span>
      )}
      <GoneValue name={value} />
    </div>
  );
}

/** A group in a group is as deep as it is drawn. What is deeper is told in words. */
const DEEPEST = 1;
const WAYS: { value: Way; title: string }[] = [
  { value: "all", title: "Match all" },
  { value: "any", title: "Match any" },
];

const capital = (words: string) => `${words.charAt(0).toUpperCase()}${words.slice(1)}`;

interface DeepProps extends PartProps {
  depth: number;
  /** One was taken away, and what is left is no group any more: who has it says where the focus goes. */
  onLast: () => void;
}

function Part({ depth, onLast, ...props }: DeepProps) {
  const { condition, tell, onChange } = props;
  if (asked(condition)) return <Sentence {...props} />;
  if (groupOf(condition) && depth <= DEEPEST) return <Several {...props} {...{ depth, onLast }} />;
  return (
    <Kept
      onAway={
        depth === 0
          ? () => {
              onLast();
              onChange(() => undefined);
            }
          : undefined
      }
    >
      {capital(inWords(condition, tell))}
    </Kept>
  );
}

function Several({ condition, tell, isMoment, depth, onLast, onChange }: DeepProps) {
  const { way, parts } = groupOf(condition) as { way: Way; parts: readonly Condition[] };
  const { keys } = useKeys(parts, IN_PLACE);
  const away = useRef<(HTMLButtonElement | null)[]>([]);
  const focusAfter = useFocusAfter((at) => away.current[Math.min(at, parts.length - 1)]);
  /** Does it to the parts there are by then. */
  const onParts = (change: (parts: readonly Condition[]) => readonly unknown[] | typeof GONE, how?: How) =>
    onChange((now) => {
      const group = groupOf(now);
      const next = group && change(group.parts);
      if (!next || next === GONE) return GONE;
      return next.length === 0 ? undefined : grouped(group.way, next);
    }, how);
  const remove = (part: Condition, at: number) => {
    if (parts.length > 2) focusAfter(at);
    else onLast();
    onChange((now) => {
      const group = groupOf(now);
      const next = group && removeItem(part, at)(group.parts);
      if (!next || next === GONE) return GONE;
      // One alone is a sentence, and no group any more.
      return next.length > 1 ? grouped(group.way, next) : (next[0] as Condition | undefined);
    });
  };
  const add = (part: Condition) => onParts((all) => [...all, part]);
  const other = way === "all" ? "any" : "all";
  return (
    <div className={depth > 0 ? `${styles.several} ${styles.inner}` : styles.several}>
      {(parts.length > 1 || depth > 0) && (
        <Segments
          label="Required matches"
          options={WAYS}
          value={way}
          onValue={(next) =>
            onChange((now) => {
              const group = groupOf(now);
              return group ? grouped(next, group.parts) : GONE;
            })
          }
        />
      )}
      <ul>
        {parts.map((part, at) => {
          const isGroup = groupOf(part) !== undefined && depth < DEEPEST;
          return (
            <li key={keys[at]}>
              <Part
                {...{ condition: part, tell, isMoment }}
                depth={depth + 1}
                onLast={() => focusAfter(at)}
                onChange={(change, how) =>
                  onParts(
                    (all) => {
                      const next = change(part);
                      if (next === GONE) return GONE;
                      return next === undefined ? removeItem(part, at)(all) : changeItem(part, at, next)(all);
                    },
                    { ...how, as: how?.as && `${at} ${how.as}` },
                  )
                }
              />
              <p className={styles.foot}>
                <Truth condition={part} of={isGroup ? "Together" : undefined} />
                <Button
                  ref={(button) => {
                    away.current[at] = button;
                  }}
                  kind="bare"
                  icon="close"
                  tip="Remove"
                  aria-label={`Remove ${inWords(part, tell)}`}
                  onClick={() => remove(part, at)}
                />
              </p>
            </li>
          );
        })}
      </ul>
      <div className={styles.add}>
        <ValueButton
          label={depth > 0 ? "Add condition here" : "Add condition"}
          chosen=""
          onChoose={(value) => add(firstOf(value, tell))}
        />
        {depth < DEEPEST && (
          <ValueButton
            label={other === "any" ? "One of several" : "Several together"}
            chosen=""
            onChoose={(value) => add(grouped(other, [firstOf(value, tell)]))}
          />
        )}
      </div>
    </div>
  );
}

interface Props {
  value: Condition | undefined;
  /** What is so without one, in a sentence. */
  none?: ReactNode;
  /** It is for what happens once, such as an alert: then a value can be asked whether it changes. */
  isMoment?: boolean;
  /** It belongs to something that always has one and says itself whether it is true: neither is here, and nothing takes all of it away. */
  isPart?: boolean;
  onChange: OnChange;
}

/** When something is so, as a sentence: "Processor load is over 80 %". It stands in a FormProvider. */
export function ConditionChooser(props: Props) {
  const box = useRef<HTMLDivElement>(null);
  return (
    // It is several controls, and in a field all of them together have its name.
    // biome-ignore lint/a11y/useSemanticElements: a fieldset has its name in itself.
    <div ref={box} role="group" className={styles.condition} {...useFieldGroup()}>
      <NoField>
        <Whole {...props} box={box} />
      </NoField>
    </div>
  );
}

function Whole(props: Props & { box: RefObject<HTMLDivElement | null> }) {
  const { value, none, isMoment = false, isPart = false, onChange, box } = props;
  const tell = useTell();
  const away = useRef<HTMLButtonElement>(null);
  const start = useRef<HTMLDivElement>(null);
  // Taking away what is left, or else choosing the first one again.
  const focusAfter = useFocusAfter(() => away.current ?? start.current?.querySelector("button"));
  /** The one that was added is the last, or the only one. Its value comes first in it. */
  const focusAdded = useFocusAfter(() =>
    (box.current?.querySelector("ul > li:last-child") ?? box.current)?.querySelector("button"),
  );
  if (value === undefined)
    return (
      <>
        {none && <small>{none}</small>}
        <div ref={start} className={styles.add}>
          <ValueButton
            label="Choose a value"
            chosen=""
            onChoose={(next) => {
              focusAdded(0);
              onChange(() => firstOf(next, tell));
            }}
          />
        </div>
      </>
    );
  const isOne = asked(value) !== undefined;
  const isSeveral = groupOf(value) !== undefined;
  return (
    <>
      <Part condition={value} depth={0} onLast={() => focusAfter(0)} {...{ tell, isMoment, onChange }} />
      {!isPart && (
        <p className={styles.foot}>
          <Truth condition={value} of={isSeveral ? "All in all" : undefined} />
          {(isOne || isSeveral) && (
            <Button
              ref={away}
              onClick={() => {
                focusAfter(0);
                onChange(() => undefined);
              }}
            >
              Remove
            </Button>
          )}
        </p>
      )}
      {isOne && (
        <div className={styles.add}>
          <ValueButton
            label="Add another condition"
            chosen=""
            onChoose={(next) => {
              focusAdded(0);
              onChange((now) => (now === undefined ? GONE : grouped("all", [now, firstOf(next, tell)])));
            }}
          />
        </div>
      )}
    </>
  );
}
