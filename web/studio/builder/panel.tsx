import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Setting, Widget, WireChecked, WireFinding } from "../../formats/types.ts";
import { Details, Group } from "../../ui/details.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import type { How } from "../files/document.ts";
import { put } from "../files/fields.ts";
import { idOf } from "../files/own.ts";
import { Form } from "../form/form.tsx";
import { Line } from "../form/line.tsx";
import { Name } from "../form/name.tsx";
import { type Chosen, defaultOf, GONE } from "../form/settings.ts";
import { inWords } from "../form/words.ts";
import { IconChoice } from "../pick/icon/icon.tsx";
import { FieldLine, type SetSpec } from "../pick/part/controls.tsx";
import { fieldsOf, othersIn, type Field as PartField } from "../pick/part/fields.ts";
import { LONGEST, MOST } from "../pick/part/limits.ts";
import { kindOf, lineOf, nameOf, type Part, settingsIn } from "../pick/part/parts.ts";
import { sourceFor } from "../pick/part/put.ts";
import { asPiece, canDiffer, MOST_TAKES, takesOf } from "../pick/part/shared.ts";
import type { Fields } from "../pick/part/words.ts";
import { originOf } from "../pick/widget/kinds.ts";
import { send, whyNot } from "../server.ts";
import styles from "./panel.module.css";
import { Takes } from "./shared.tsx";
import { changePart, idOfShared, isSharedPart, type Work } from "./work.ts";

interface SettingsProps {
  title: string;
  settings: readonly Setting[];
  chosen: Chosen | undefined;
  onChosen: (to: (now: Chosen | undefined) => Chosen | undefined) => void;
}

/** What is chosen on a card for the widget's settings. Here it is only tried: the card on the page keeps its own. */
function Tried({ title, settings, chosen, onChosen }: SettingsProps) {
  const change = useCallback<Parameters<typeof Form>[0]["onChange"]>(
    (to) => {
      onChosen((now) => {
        const next = to(now);
        return next === GONE ? now : next;
      });
      return undefined;
    },
    [onChosen],
  );
  if (settings.length === 0) return null;
  return (
    <div data-tried>
      <Form title={title} id="builder.settings" settings={settings} chosen={chosen} onChange={change}>
        <small className={styles.about}>Preview changes here. Each card keeps its own settings.</small>
      </Form>
    </div>
  );
}

/** Goes to the control of a setting, in the group over the part's own. */
function goTo(title: string) {
  const labels = document.querySelectorAll<HTMLElement>("aside [data-tried] label");
  const label = [...labels].find(({ textContent }) => textContent === title);
  label?.scrollIntoView({ block: "center" });
  const line = label?.parentElement?.parentElement;
  line?.querySelector<HTMLElement>('input, select, [role="radio"][tabindex="0"], button')?.focus();
}

interface PartProps extends Omit<SettingsProps, "title" | "settings"> {
  work: Work;
  part: Part;
  fields: Fields;
  written: (id: string) => string;
  /** What is wrong in the widget, and why it isn't saved. */
  wrong: readonly WireFinding[];
  trouble: string | undefined;
  onClose: () => void;
  /** Lets each card choose a field of it. */
  onTie: (field: PartField) => void;
  /** What can be done with all of it, and what else there is to know. */
  children?: ReactNode;
}

/** All that can be said of one part: first what the widget's settings say of it, and then its own. */
export function PartPanel({
  work,
  part,
  fields,
  written,
  wrong,
  trouble,
  chosen,
  onChosen,
  onClose,
  onTie,
  children,
}: PartProps) {
  const { widget } = work;
  const { at, spec } = part;
  const kind = kindOf(spec);
  const setSpec = useCallback<SetSpec>(
    (to, how) => void changePart(work, at, to, { ...how, as: how?.as && `${at} ${how.as}` }),
    [work, at],
  );
  const { settings = [] } = widget;
  const its = settingsIn(spec);
  const own = wrong.filter((one) => partOf(widget, one)?.at === at);
  const others = othersIn(kind, spec);
  const settingTitle = (id: string) => settings.find((one) => one.id === id)?.title;
  const isInShared = isSharedPart(work.name);
  /** Whether this field can be another one in each place, and what lets it. */
  const tieFor = ({ key, control }: PartField) => {
    if (!isInShared) return settings.length < MOST.settings ? onTie : undefined;
    const isOne = control.is === "value" || control.is === "text";
    return isOne && takesOf(widget).length < MOST_TAKES && canDiffer(control.is, spec[key]) ? onTie : undefined;
  };
  return (
    <Details title={nameOf(spec)} about={part.of} onClose={onClose}>
      {(trouble || own.length > 0) && (
        <Group>
          <Note kind="alert">
            {own.length === 0 ? trouble : trouble && <p>Not saved yet:</p>}
            {own.map(({ at, problem }) => (
              <p key={`${at} ${problem}`}>{`${problem}.`}</p>
            ))}
          </Note>
        </Group>
      )}
      {children}
      <Tried
        title="From the widget's settings"
        settings={settings.filter(({ id }) => its.includes(id))}
        {...{ chosen, onChosen }}
      />
      <Takes {...{ spec, fields, written, setSpec }} />
      {fieldsOf(kind, spec).map((group) => (
        <Group key={group.title} title={group.title}>
          {group.fields.map((field) => (
            <FieldLine
              key={field.key}
              {...{ field, spec, fields, written, setSpec, settingTitle }}
              onSetting={(id) => goTo(settingTitle(id) ?? "")}
              onTie={tieFor(field)}
              tieTip={isInShared ? "May differ per widget" : undefined}
              usualOf={(id) => {
                const own = settings.find((one) => one.id === id);
                return own && defaultOf(own);
              }}
            />
          ))}
        </Group>
      ))}
      {others.length > 0 && (
        <Group title="Also in its file">
          <small className={styles.about}>These stay as they are.</small>
          <dl className={styles.others}>
            {others.map(([name, value]) => (
              <div key={name}>
                <dt>{inWords(name)}</dt>
                <dd>
                  <code>{typeof value === "string" ? value : JSON.stringify(value)}</code>
                </dd>
              </div>
            ))}
          </dl>
        </Group>
      )}
    </Details>
  );
}

/** The part that something is wrong in. The checker says a place as `view.col[1].gauge`. */
const partOf = (widget: Widget, { at }: WireFinding): Part | undefined =>
  lineOf(widget, at.replace(/\[(\d+)\]/g, ".$1").replaceAll(".", "/")).at(-1);

/** It throws when the server can't say. */
export async function mistakesIn({ name, isMine }: Work, widget: Widget): Promise<WireFinding[]> {
  if (isSharedPart(name)) return mistakesOf("pieces", idOfShared(name), asPiece(widget));
  // As the copy of it will say, so its own values are found.
  const source = isMine || originOf(name) !== "package" ? undefined : sourceFor(name, widget);
  const doc = source && /[{"]this\./.test(JSON.stringify(widget)) ? { ...widget, source } : widget;
  const id = isMine ? idOf(name) : "new";
  return mistakesOf("widgets", id, doc);
}

export async function mistakesOf(kind: "widgets" | "pieces", id: string, doc: object): Promise<WireFinding[]> {
  const answer = await send("POST", `/api/check/${kind}/${encodeURIComponent(id)}`, doc);
  if (!answer.ok) throw new Error(await whyNot(answer));
  const { findings } = (await answer.json()) as WireChecked;
  return findings.filter(({ level }) => level === "error");
}

/**
 * What the checker finds wrong in it, whoever's it is. It is asked once nothing was changed for a moment. `came`: how somebody else's is
 * without a change. What is said of that isn't the user's mistake: the checker can't see the files beside it, and misses them.
 */
export function useWrong(work: Work, came: Widget | undefined): WireFinding[] {
  const [wrong, setWrong] = useState<WireFinding[]>([]);
  const { name, widget, isMine } = work;
  // biome-ignore lint/correctness/useExhaustiveDependencies: these are all that it looks at of the work.
  useEffect(() => {
    let isOver = false;
    const check = async () => {
      const asCame = isMine || !came ? [] : mistakesIn(work, came);
      const [now, before] = await Promise.all([mistakesIn(work, widget), asCame]);
      const isNew = (one: WireFinding) => !before.some(({ at, problem }) => at === one.at && problem === one.problem);
      if (!isOver) setWrong(now.filter(isNew));
    };
    const timer = setTimeout(() => check().catch(() => {}), 500);
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  }, [name, widget, isMine, came]);
  return wrong;
}

interface WholeProps extends Omit<SettingsProps, "title" | "settings"> {
  work: Work;
  /** Whose it is, in words. */
  whose: string;
  wrong: readonly WireFinding[];
  /** Why it isn't saved. */
  trouble: string | undefined;
  /** Its arrangements, settings and presets. */
  children?: ReactNode;
}

/** What can be said of the widget itself, when no part of it is chosen. */
export function WholePanel({ work, whose, wrong, trouble, chosen, onChosen, children }: WholeProps) {
  const { widget, change } = work;
  const set = (key: "title" | "about" | "icon", value: string | undefined, how?: How) =>
    change((now) => put(now, key, value) as Widget, how);
  const { settings = [] } = widget;
  // One that isn't typed in shows what undo brings back.
  const typed = useRef(widget.title);
  const [turns, setTurns] = useState(0);
  useEffect(() => {
    if (typed.current === widget.title) return;
    typed.current = widget.title;
    setTurns((count) => count + 1);
  }, [widget.title]);
  const found = useMemo(() => wrong.slice(0, 5), [wrong]);
  return (
    <Details title={widget.title} about={whose}>
      {(trouble || found.length > 0 || widget.script) && (
        <Group>
          {trouble && <Note kind="alert">{trouble}</Note>}
          {found.length > 0 && !trouble && (
            <Note kind="alert">
              {found.map(({ at, problem }) => (
                <p key={`${at} ${problem}`}>{`${problem}${at && ` (${at})`}.`}</p>
              ))}
            </Note>
          )}
          {widget.script && (
            <Note>
              <p>
                A script decides what this widget shows, each time a value changes. So its parts are only shown here: a
                change to one of them would be gone the next moment. What it shows is changed in its file view.js.
              </p>
            </Note>
          )}
        </Group>
      )}
      <Group>
        <Name
          key={turns}
          title={widget.title}
          onName={(title) => {
            typed.current = title;
            set("title", title, { as: "title", isTyped: true });
          }}
        />
        {!isSharedPart(work.name) && (
          <Field label="Short description">
            <Text
              value={widget.about ?? ""}
              maxLength={LONGEST.about}
              onChange={({ target }) => set("about", target.value || undefined, { as: "about", isTyped: true })}
            />
          </Field>
        )}
        <Line isWide label="Icon">
          <IconChoice
            value={widget.icon}
            none="None"
            onValue={(next, isTyped) =>
              typeof next === "string" && next && set("icon", next, isTyped ? { as: "icon", isTyped } : undefined)
            }
          />
        </Line>
      </Group>
      <Tried title="Preview settings" settings={settings} {...{ chosen, onChosen }} />
      {children}
    </Details>
  );
}
