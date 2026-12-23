import { type ReactNode, useState } from "react";
import type { Preset, Setting, SettingOption, Unit, ValueSetting, Widget } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Group } from "../../ui/details.tsx";
import { MenuButton } from "../../ui/menu.tsx";
import { Note } from "../../ui/note.tsx";
import { NumberField } from "../../ui/number.tsx";
import { Switch } from "../../ui/switch.tsx";
import type { How } from "../files/document.ts";
import { put } from "../files/fields.ts";
import { idFor } from "../files/names.ts";
import { same } from "../files/parts.ts";
import { Draft } from "../form/draft.tsx";
import { FormField } from "../form/field.tsx";
import { Line } from "../form/line.tsx";
import { Ordered } from "../form/ordered.tsx";
import { type Chosen, defaultOf, GONE, type ListChange, wear } from "../form/settings.ts";
import { ConditionChooser } from "../pick/condition/condition.tsx";
import { LEAST, LONGEST, MOST } from "../pick/part/limits.ts";
import { isNot } from "../pick/part/move.ts";
import {
  changeSetting,
  KINDS,
  newPreset,
  newSetting,
  ofPreset,
  titleOfKind,
  usesOf,
  usesOfField,
  withoutSetting,
  withPresets,
  withSettings,
} from "../pick/part/settings.ts";
import styles from "./panel.module.css";
import type { More, Work } from "./work.ts";

type SetSetting = (to: (now: Setting) => Setting, how?: How) => void;
const TYPED = (as: string): How => ({ as, isTyped: true });
const isNamed = (typed: string) => (typed.trim() ? undefined : "It needs a name");
const UNITS = "% °C W V A Hz rpm fps B iB B/s bit/s s ms m/s mm hPa usd dB".split(" ") as Unit[];
const ONLY: readonly { value: string; title: string; only: ValueSetting["only"] }[] = [
  { value: "", title: "Any value", only: undefined },
  { value: "number", title: "Numbers", only: ["number"] },
  { value: "text", title: "Texts and words", only: ["text", "word"] },
  { value: "bool", title: "On or off", only: ["bool"] },
  { value: "time", title: "Times", only: ["time"] },
  { value: "list", title: "Lists", only: ["list"] },
  { value: "picture", title: "Pictures", only: ["picture"] },
];

/** Why there can't be one more. */
export const Full = ({ children }: { children: string }) => <small className={styles.about}>{children}</small>;

interface ListProps {
  settings: readonly Setting[];
  onChange: (change: ListChange) => void;
  onSet: (id: string) => SetSetting;
  /** They are the fields of a list, which has at least one and no list in it. */
  isInList?: boolean;
  /** What reads one, and the way there. */
  uses?: (id: string) => ReactNode;
}

function SettingList({ settings, onChange, onSet, isInList, uses }: ListProps) {
  const kinds = KINDS.filter(({ type }) => !isInList || type !== "list");
  const most = isInList ? MOST.fields : MOST.settings;
  const isFull = settings.length >= most;
  return (
    <Ordered
      label={isInList ? "What each one has" : "Settings"}
      items={settings}
      isChanged={(a, b) => (a as Setting).id === (b as Setting).id}
      least={isInList ? LEAST.fields : 0}
      say={(one) => ({ title: (one as Setting).title, about: titleOfKind((one as Setting).type) })}
      onChange={onChange}
      inside={(one) => (
        <>
          <Editor setting={one as Setting} set={onSet((one as Setting).id)} isInList={isInList} />
          {uses?.((one as Setting).id)}
        </>
      )}
    >
      {(open) => (
        <>
          <MenuButton
            icon="plus"
            disabled={isFull}
            label="Kinds of settings"
            items={kinds.map(({ type, title }) => ({
              id: type,
              title,
              onChoose: () => {
                onChange((now) => [...now, newSetting(type, now as Setting[])]);
                open();
              },
            }))}
          >
            {isInList ? "Add a field" : "Add a setting"}
          </MenuButton>
          {isFull && (
            <Full>{isInList ? `A list has at most ${most} fields.` : `A widget has at most ${most} settings.`}</Full>
          )}
        </>
      )}
    </Ordered>
  );
}

/** What a setting is called, what it is at first, and what its kind needs. */
function Editor({ setting, set, isInList }: { setting: Setting; set: SetSetting; isInList?: boolean }) {
  const field = (key: string, value: unknown, how?: How) =>
    set((now) => put(now as unknown as Record<string, unknown>, key, value) as unknown as Setting, how);
  const number = (key: string, label: string, value: number | undefined, more: { min?: number; max?: number } = {}) => (
    <Line label={label}>
      <NumberField className={styles.number} value={value} {...more} onValue={(next) => field(key, next)} />
    </Line>
  );
  const { type, title, hint } = setting;
  return (
    <>
      <Line label="Name" isTall>
        <Draft
          value={title}
          maxLength={LONGEST.setting}
          wrong={isNamed}
          onValue={(next) => field("title", next, TYPED("title"))}
        />
      </Line>
      <Line label="A sentence more" isTall>
        <Draft
          value={hint ?? ""}
          maxLength={LONGEST.hint}
          wrong={() => undefined}
          onValue={(next) => field("hint", next || undefined, TYPED("hint"))}
        />
      </Line>
      {type === "choice" && <Options setting={setting} set={set} />}
      {type === "value" && (
        <Line label="Which values" isWide>
          <Choice
            options={[
              ...ONLY,
              ...(ONLY.some(({ only }) => same(only, setting.only))
                ? []
                : [{ value: "own", title: "As its file says" }]),
            ].map(({ value, title }) => ({ value, title }))}
            value={ONLY.find(({ only }) => same(only, setting.only))?.value ?? "own"}
            onChange={({ target }) => {
              const next = ONLY.find(({ value }) => value === target.value);
              if (next) field("only", next.only);
            }}
          />
        </Line>
      )}
      {type === "number" && (
        <>
          {number("min", "Lowest", setting.min)}
          {number("max", "Highest", setting.max)}
          {number("step", "One step", setting.step, { min: 0.001 })}
          <Line label="Unit" isWide>
            <Choice
              options={[{ value: "", title: "None" }, ...UNITS.map((one) => ({ value: one, title: one }))]}
              value={setting.unit ?? ""}
              onChange={({ target }) => field("unit", target.value || undefined)}
            />
          </Line>
        </>
      )}
      {type === "text" && number("max", "At most so many letters", setting.max, { min: 1, max: MOST.letters })}
      {type === "values" && number("max", "At most so many", setting.max, { min: 1, max: MOST.values })}
      {type === "list" && (
        <>
          {number("max", "At most so many", setting.max, { min: 1, max: MOST.items })}
          <Line label="What each one has" isTall>
            <SettingList
              isInList
              settings={setting.fields as unknown as Setting[]}
              onChange={(to) =>
                set((now) => {
                  if (now.type !== "list") return now;
                  const next = to(now.fields);
                  return next === GONE ? now : ({ ...now, fields: next } as Setting);
                })
              }
              onSet={(id) => (to, how) =>
                set(
                  (now) => {
                    if (now.type !== "list") return now;
                    const all = (now.fields as unknown as Setting[]).map((one) => (one.id === id ? to(one) : one));
                    return { ...now, fields: all } as unknown as Setting;
                  },
                  { ...how, as: how?.as && `${id} ${how.as}` },
                )
              }
            />
          </Line>
        </>
      )}
      {type !== "picture" && (
        <FormField
          setting={{ ...setting, title: "At first", hint: isInList ? undefined : "What it is until a card chooses." }}
          value={defaultOf(setting)}
          onChange={(_, becomes, how) => {
            set((now) => {
              const next = becomes(defaultOf(now));
              return next === GONE
                ? now
                : (put(now as unknown as Record<string, unknown>, "default", next) as unknown as Setting);
            }, how);
            return undefined;
          }}
        />
      )}
      {!isInList && (
        <Line label="Only offered while" isTall>
          <ConditionChooser
            value={setting.if}
            none="It is always offered."
            onChange={(to, how) =>
              set((now) => {
                const next = to(now.if);
                return next === GONE ? now : put(now, "if", next);
              }, how)
            }
          />
        </Line>
      )}
    </>
  );
}

/** What there is to choose from. What a card has chosen is known by a word of its own, so a title can change. */
function Options({ setting, set }: { setting: Extract<Setting, { type: "choice" }>; set: SetSetting }) {
  const { options, from, many = false } = setting;
  const change = (to: (now: readonly SettingOption[]) => readonly unknown[] | typeof GONE, how?: How) =>
    set((now) => {
      const next = now.type === "choice" && now.options ? to(now.options) : GONE;
      return next === GONE ? now : ({ ...now, options: next } as Setting);
    }, how);
  return (
    <>
      <Line label="Several may be chosen">
        <Switch
          checked={many}
          onChange={({ target }) =>
            set((now) => {
              const first = [defaultOf(now) ?? []].flat() as (string | number)[];
              const next = target.checked
                ? first
                : (first[0] ?? (now.type === "choice" && now.options?.[0]?.value) ?? "");
              return { ...put(now as { many?: true }, "many", target.checked || undefined), default: next } as Setting;
            })
          }
        />
      </Line>
      {from && <small className={styles.about}>{`It offers what is in the list ${from}.`}</small>}
      {options && (
        <Line label="What there is to choose" isTall>
          <Ordered
            label="What there is to choose"
            items={options}
            isChanged={(a, b) => (a as SettingOption).value === (b as SettingOption).value}
            least={LEAST.options}
            say={(one) => ({ title: (one as SettingOption).title })}
            onChange={change}
            inside={(one) => {
              const { value, title } = one as SettingOption;
              return (
                <Draft
                  aria-label="Its name"
                  value={title}
                  maxLength={LONGEST.option}
                  wrong={isNamed}
                  onValue={(next) =>
                    change(
                      (all) => all.map((own) => (own.value === value ? { ...own, title: next } : own)),
                      TYPED(`${value}`),
                    )
                  }
                />
              );
            }}
          >
            {(open) => (
              <>
                <Button
                  icon="plus"
                  disabled={options.length >= MOST.options}
                  onClick={() => {
                    change((all) => {
                      const title = `Choice ${all.length + 1}`;
                      const taken = new Set(all.map(({ value }) => String(value)));
                      return [...all, { value: idFor(title, taken, "choice"), title }];
                    });
                    open();
                  }}
                >
                  Add a choice
                </Button>
                {options.length >= MOST.options && <Full>{`There are at most ${MOST.options} to choose from.`}</Full>}
              </>
            )}
          </Ordered>
        </Line>
      )}
    </>
  );
}

interface Props {
  work: Work;
  /** What is chosen now, here where it is only tried. */
  chosen: Chosen | undefined;
  onChosen: (to: (now: Chosen | undefined) => Chosen | undefined) => void;
  onChoose: (at: string) => void;
}

/** What is asked when a list setting would lose a field that parts say something by. */
function withoutFields(widget: Widget, before: Setting | undefined, to: (now: Setting) => Setting): More | undefined {
  const after = before && to(before);
  if (before?.type !== "list" || after?.type !== "list") return undefined;
  const gone = before.fields.filter(({ id }) => !after.fields.some((one) => one.id === id));
  const says = gone.flatMap(({ id, title }) => {
    const names = usesOfField(widget, before.id, id);
    return names.length > 0
      ? [`“${title}” is used by: ${names.join(", ")}. As long as something says that, the widget can't be without it.`]
      : [];
  });
  return says.length > 0
    ? { says, title: `Take “${gone[0]?.title}” out of “${before.title}”?`, yes: "Take it out" }
    : {};
}

/** The settings that each card has of this widget. */
export function OwnSettings({ work, onChoose }: Pick<Props, "work" | "onChoose">) {
  const { widget, change } = work;
  const { settings = [], presets = [] } = widget;
  const [why, setWhy] = useState<string>();
  const remove = ({ id, title }: Setting) => {
    const gone = withoutSetting(widget, id);
    if (isNot(gone)) return setWhy(`“${title}” stays. ${gone.why}.`);
    const { parts, others } = usesOf(widget, id);
    const names = [...new Set([...parts.map(({ name }) => name), ...others])];
    const inPresets = presets.filter(({ settings }) => Object.hasOwn(settings, id)).length;
    const says = [
      names.length > 0 && `It is used by: ${names.join(", ")}. There it is from now on what it was at first.`,
      gone.parts > 0 &&
        `${gone.parts === 1 ? "One part goes along, as nothing would show it" : `${gone.parts} parts go along, as nothing would show them`} without the setting.`,
      inPresets > 0 && `${inPresets} of its presets say something by it, and don't any more.`,
      widget.script && "Its script can read it too. That isn't looked at here.",
    ].filter((one) => typeof one === "string");
    change(
      (now) => {
        const next = withoutSetting(now, id);
        return isNot(next) ? undefined : next.widget;
      },
      { isWhole: true },
      { says, title: `Delete the setting “${title}”?`, yes: "Delete it" },
    );
  };
  const onChange = (to: ListChange) => {
    setWhy(undefined);
    const next = to(settings);
    const gone = next !== GONE && settings.find((one) => !next.includes(one));
    if (gone) return remove(gone);
    change((now) => {
      const next = to(now.settings ?? []);
      return next === GONE ? undefined : withSettings(now, next as Setting[]);
    });
  };
  return (
    <Group title="Its settings">
      <small className={styles.about}>
        What each card can choose for itself. At a part, “Let each card choose this” makes one that it follows.
      </small>
      <SettingList
        settings={settings}
        onChange={onChange}
        onSet={(id) => (to, how) =>
          change(
            (now) => changeSetting(now, id, to),
            { ...how, as: how?.as && `setting ${id} ${how.as}` },
            withoutFields(
              widget,
              settings.find((one) => one.id === id),
              to,
            ),
          )
        }
        uses={(id) => {
          const { parts, others } = usesOf(widget, id);
          if (parts.length + others.length === 0) return <small className={styles.about}>Nothing uses it yet.</small>;
          return (
            <Line label="Used by" isTall>
              <div className={styles.uses}>
                {parts.slice(0, 8).map(({ at, name }) => (
                  <Button key={at} onClick={() => onChoose(at)}>
                    {name}
                  </Button>
                ))}
                {parts.length > 8 && <small>{`and ${parts.length - 8} more parts`}</small>}
                {others.length > 0 && <small>{others.join(", ")}</small>}
              </div>
            </Line>
          );
        }}
      />
      {why && <Note kind="alert">{why}</Note>}
    </Group>
  );
}

/** Ready-made choices of its settings. */
export function Presets({ work, chosen, onChosen }: Omit<Props, "onChoose">) {
  const { widget, change } = work;
  const { settings = [], presets = [] } = widget;
  if (settings.length === 0) return null;
  const isAny = Object.keys(ofPreset(widget, chosen)).length > 0;
  const changePresets = (to: (now: readonly Preset[], widget: Widget) => readonly unknown[] | typeof GONE, how?: How) =>
    change((now) => {
      const next = to(now.presets ?? [], now);
      return next === GONE ? undefined : withPresets(now, next as Preset[]);
    }, how);
  const setOne = (id: string, to: (one: Preset, widget: Widget) => Preset, how?: How) =>
    changePresets(
      (all, now) => (all.some((one) => one.id === id) ? all.map((one) => (one.id === id ? to(one, now) : one)) : GONE),
      how,
    );
  return (
    <Group title="Its presets">
      <small className={styles.about}>
        {isAny
          ? "Choices that go well together, to take with one press. A new one is what is chosen under “Try its settings” now."
          : "Choices that go well together. Choose something under “Try its settings” first, and make a preset of it here."}
      </small>
      <Ordered
        label="Presets"
        items={presets}
        isChanged={(a, b) => (a as Preset).id === (b as Preset).id}
        say={(one) => {
          const count = Object.keys((one as Preset).settings).length;
          return { title: (one as Preset).title, about: `${count} ${count === 1 ? "setting" : "settings"}` };
        }}
        onChange={(to) => changePresets(to)}
        inside={(one) => {
          const { id, title } = one as Preset;
          return (
            <>
              <Line label="Name" isTall>
                <Draft
                  value={title}
                  maxLength={LONGEST.preset}
                  wrong={isNamed}
                  onValue={(next) => setOne(id, (now) => ({ ...now, title: next }), TYPED(`preset ${id}`))}
                />
              </Line>
              <Buttons>
                <Button onClick={() => onChosen((now) => wear(settings, presets, one as Preset, now))}>Try it</Button>
                <Button
                  disabled={!isAny}
                  onClick={() => setOne(id, (now, widget) => ({ ...now, settings: ofPreset(widget, chosen) }))}
                >
                  Make it what is chosen now
                </Button>
              </Buttons>
            </>
          );
        }}
      >
        {(open) => (
          <>
            <Button
              icon="plus"
              disabled={!isAny || presets.length >= MOST.presets}
              onClick={() => {
                changePresets((all, now) => [...all, newPreset(now, chosen, `Preset ${all.length + 1}`)]);
                open();
              }}
            >
              Make a preset
            </Button>
            {presets.length >= MOST.presets && <Full>{`A widget has at most ${MOST.presets} presets.`}</Full>}
          </>
        )}
      </Ordered>
    </Group>
  );
}
