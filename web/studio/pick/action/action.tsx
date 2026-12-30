import { useContext, useRef, useState } from "react";
import type { Action, Actions } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { MenuButton } from "../../../ui/menu.tsx";
import { Note } from "../../../ui/note.tsx";
import type { How } from "../../files/document.ts";
import { useFormAround } from "../../form/around.tsx";
import { Line } from "../../form/line.tsx";
import { Ordered } from "../../form/ordered.tsx";
import { changeItem, GONE } from "../../form/settings.ts";
import { actionInWords, inWords, stepInWords } from "../../form/words.ts";
import { ToPackage } from "../gone.tsx";
import { IconChoice } from "../icon/icon.tsx";
import { Kept } from "../kept.tsx";
import { Opener } from "../opener.tsx";
import { ProgramChooser } from "../program/chooser.tsx";
import { PROGRAM, START } from "../program/list.ts";
import { ProgramStep } from "../program/step.tsx";
import { Template, useKept } from "../template.tsx";
import styles from "./action.module.css";
import { ArrangementLine } from "./arrangement.tsx";
import { listsFor, SURE, useOffered } from "./commands.ts";
import { ByItself, notByItself } from "./itself.ts";
import { CommandList } from "./list.tsx";
import {
  ARRANGE_MONITORS,
  ARRANGEMENT,
  begin,
  type Change,
  changed,
  commandOf,
  givenTo,
  isFilled,
  isKey,
  kindOf,
  MOST,
  NONE,
  PICTURE,
  SET_WALLPAPER,
  startOf,
  stepsOf,
  typeOf,
  type Word,
  type Words,
  withWord,
} from "./steps.ts";
import { WallpaperLine } from "./wallpaper.tsx";
import { WordLine } from "./word.tsx";

type Say<T> = (next: T, how?: How) => void;

/** The name of a page or a screen is chosen from those there are. One that follows a value is only told. */
function ToLine(props: { label: string; to: string; all: { value: string; title: string }[]; onValue: Say<string> }) {
  const { label, to, all, onValue } = props;
  return (
    <Line isWide label={label}>
      {isFilled(to) ? (
        <Kept away="Choose one" onAway={all[0] && (() => onValue(all[0].value))}>
          The one that {to.replace(/[{}]/g, "")} says then
        </Kept>
      ) : (
        <Choice options={all} value={to} onChange={({ target }) => onValue(target.value)} />
      )}
    </Line>
  );
}

function useScreens() {
  const { screens } = useFormAround();
  const all = [...screens.values()].flatMap(({ name, doc }) => (doc ? [{ value: name, title: doc.title }] : []));
  // The user's own first.
  return all.sort((a, b) => Number(b.value.startsWith("mine/")) - Number(a.value.startsWith("mine/")));
}

function CommandStep({ step, onValue }: { step: { do: string; with?: Words }; onValue: Say<Action> }) {
  const { can, names, isScene } = useFormAround();
  const offered = useOffered();
  const isItself = useContext(ByItself);
  const name = names.command(step.do) ?? step.do;
  const about = commandOf(can, name);
  const own = offered.find((one) => one.name === name);
  const words = step.with ?? {};
  const { confirm } = about?.command ?? {};
  const lack = !about
    ? "Action unavailable. Check the package and its version in Marketplace."
    : own
      ? own.lack && `${own.lack}. ${isScene ? "This step fails" : "Touch is disabled"} until this is resolved.`
      : "Connection missing. Reconnect in Data sources to enable touch.";
  return (
    <>
      <Line label="What" isTall hint={own && `For ${own.of}`}>
        {about ? (
          <Opener
            opens={(by, close) => (
              <CommandList
                by={by}
                chosen={name}
                onChoose={(one) => one.name !== name && onValue(begin(one.name, one.about, { do: name, with: words }))}
                onClose={close}
              />
            )}
          >
            {about.command.title}
          </Opener>
        ) : (
          // Another one would do away with what this was given.
          <span>{step.do}</span>
        )}
      </Line>
      {givenTo(about, words).map(({ key, needs, isFixed }) =>
        name === START && key === PROGRAM ? (
          <ProgramStep key={key} id={String(words[key] ?? "")} onChoose={(id) => onValue(withWord(step, key, id))} />
        ) : name === SET_WALLPAPER && key === PICTURE ? (
          <WallpaperLine
            key={key}
            value={String(words[key] ?? "")}
            onValue={(picture) => onValue(withWord(step, key, picture))}
          />
        ) : name === ARRANGE_MONITORS && key === ARRANGEMENT ? (
          <ArrangementLine
            key={key}
            value={String(words[key] ?? "")}
            onValue={(id) => onValue(withWord(step, key, id))}
          />
        ) : (
          <WordLine
            key={key}
            id={key}
            needs={needs}
            isFixed={isFixed}
            start={needs && startOf(needs.type, name, key)}
            lists={listsFor(name, key, words)}
            fits={(value) => !isItself || notByItself(withWord(step, key, value)) !== "microphone"}
            value={words[key]}
            onValue={(next, how) => onValue(withWord(step, key, next), { ...how, as: how?.as && `${key} ${how.as}` })}
          />
        ),
      )}
      {confirm && (
        <Note>
          <p>{SURE[confirm]} before it is done. The command asks for that, and nothing here can leave it out.</p>
        </Note>
      )}
      {lack && (
        <Note>
          <p>{lack}</p>
          <ToPackage name={name} />
        </Note>
      )}
    </>
  );
}

/** What the widget remembers by a name, and what it is after this. */
function RememberStep({ set, onValue }: { set: Words; onValue: Say<Action> }) {
  const { memory } = useFormAround();
  const [only, ...more] = Object.keys(set);
  return (
    <>
      {more.length === 0 && (
        <Line isWide label="Which">
          <Choice
            options={Object.keys(memory).map((id) => ({ value: id, title: inWords(id) }))}
            value={only}
            onChange={({ target }) => onValue({ remember: { [target.value]: memory[target.value] as Word } })}
          />
        </Line>
      )}
      {Object.entries(set).map(([id, word]) => {
        const first = memory[id] as Word | undefined;
        return (
          <WordLine
            key={id}
            id={id}
            needs={{ type: typeOf(first ?? word), isOptional: false }}
            start={NONE[typeOf(first ?? word)]}
            value={word}
            onValue={(next, how) =>
              next !== undefined &&
              onValue({ remember: { ...set, [id]: next } }, { ...how, as: how?.as && `${id} ${how.as}` })
            }
          />
        );
      })}
    </>
  );
}

/** What is on a key. */
function KeyName({ value = "", onValue }: { value?: string; onValue: Say<string | undefined> }) {
  const isKept = useKept(value);
  return (
    <Line isWide label="Name">
      {isKept ? (
        <Kept away="Choose another" onAway={() => onValue(undefined)}>
          What {value.replace(/[{}]/g, "")} is then
        </Kept>
      ) : (
        <Template
          value={value}
          maxLength={80}
          onValue={(next) => onValue(next || undefined, { as: "typed", isTyped: true })}
        />
      )}
    </Line>
  );
}

/** After how many minutes a card that fills the display goes back by itself. */
const STAYS = [0, 1, 5, 15, 30, 60, 180];
/** As the Web page widget has it in its settings. */
function inMinutes(minutes: number): string {
  if (minutes === 0) return "Never automatically";
  const [count, unit] = minutes % 60 === 0 ? [minutes / 60, "hour"] : [minutes, "minute"];
  return `After ${count} ${unit}${count === 1 ? "" : "s"}`;
}

function FullStep({ full, onValue }: { full: number; onValue: Say<Action> }) {
  const all = STAYS.includes(full) ? STAYS : [...STAYS, full].sort((a, b) => a - b);
  return (
    <Line isWide label="Close full screen" hint="Time runs from opening, or from your last touch outside the web page.">
      <Choice
        options={all.map((minutes) => ({ value: String(minutes), title: inMinutes(minutes) }))}
        value={String(full)}
        onChange={({ target }) => onValue({ full: Number(target.value) })}
      />
    </Line>
  );
}

const withKeys = (keys: readonly unknown[]) => ({ keys }) as unknown as Action;

function KeysStep(props: { keys: readonly unknown[]; depth: number; onValue: Say<Action> }) {
  const { keys, depth, onValue } = props;
  const around = useFormAround();
  const say = (one: unknown, at: number) => {
    if (!isKey(one)) return { title: `Button ${at + 1}`, about: "Unsupported version" };
    const does = actionInWords(one.tap, around);
    return one.title ? { title: one.title, about: does } : { title: does };
  };
  return (
    <Ordered
      label="Buttons"
      items={keys}
      say={say}
      // One key has to be there. All of them go with the step.
      least={1}
      onChange={(change) => {
        const next = change(keys);
        if (next !== GONE) onValue(withKeys(next));
      }}
      inside={(one, at) => {
        if (!isKey(one)) return <small>This key can't be changed here. It is kept until you remove it.</small>;
        const set = (field: "title" | "icon" | "tap", value: unknown, how?: How) => {
          const { [field]: _, ...rest } = one;
          // In its place, so the file stays as it was written.
          const next = value === undefined ? rest : { ...one, [field]: value };
          onValue(withKeys(keys.with(at, next)), { ...how, as: how?.as && `${at} ${field} ${how.as}` });
        };
        return (
          <>
            <KeyName value={one.title} onValue={(next, how) => set("title", next, how)} />
            <Line isWide label="Icon">
              <IconChoice
                value={(one.icon ?? "") as ""}
                none="None"
                onValue={(icon) => set("icon", icon || undefined)}
              />
            </Line>
            <Line isTall label="On tap">
              <ActionChooser
                label="On tap"
                value={one.tap}
                depth={depth + 1}
                isNeeded
                onChange={(change, how) => {
                  const next = change(one.tap);
                  if (next !== GONE && next !== undefined) set("tap", next, how);
                }}
              />
            </Line>
          </>
        );
      }}
    >
      {(open) =>
        keys.length < MOST.keys && (
          <AddStep
            title="Add a key"
            depth={depth + 1}
            onAdd={(tap) => {
              onValue(withKeys([...keys, { tap }]));
              open();
            }}
          />
        )
      }
    </Ordered>
  );
}

export function StepFields(props: { step: unknown; depth: number; onValue: Say<Action> }) {
  const { step, depth, onValue } = props;
  const { pages } = useFormAround();
  const screens = useScreens();
  const kind = kindOf(step, depth);
  // It is of the kind that was found.
  const { page, screen, remember, keys, full } = (step ?? {}) as Record<string, never>;
  switch (kind) {
    case "page":
      return (
        <ToLine
          label="Page"
          to={page}
          all={pages.map(({ id, title }) => ({ value: id, title }))}
          onValue={(to) => onValue({ page: to })}
        />
      );
    case "screen":
      return <ToLine label="Screen" to={screen} all={screens} onValue={(to) => onValue({ screen: to })} />;
    case "do":
      return <CommandStep step={step as { do: string }} onValue={onValue} />;
    case "remember":
      return <RememberStep set={remember} onValue={onValue} />;
    case "full":
      return <FullStep full={full} onValue={onValue} />;
    case "keys":
      return <KeysStep keys={keys} depth={depth} onValue={onValue} />;
    default:
      return (
        <div className={styles.other}>
          <small>This can't be changed here. It is kept as it is, or all of it is taken away.</small>
          <code>{JSON.stringify(step)}</code>
        </div>
      );
  }
}

/** Chooses what is done, and then to what. Nothing of it is done here. */
export function AddStep({ title, depth, onAdd }: { title: string; depth: number; onAdd: (step: Action) => void }) {
  const { pages, memory, isCard } = useFormAround();
  const isItself = useContext(ByItself);
  const screens = useScreens();
  const button = useRef<HTMLButtonElement>(null);
  const [by, setBy] = useState<Element>();
  const [isStarting, setStarting] = useState(false);
  const [first] = Object.keys(memory);
  const items = [
    { id: "page", title: "Go to a page", off: !pages[0], onChoose: () => onAdd({ page: pages[0].id }) },
    { id: "do", title: "Run action", onChoose: () => setBy(button.current ?? undefined) },
    { id: "program", title: "Start a program", onChoose: () => setStarting(true) },
    ...(depth === 0
      ? [
          {
            id: "keys",
            title: "Open more buttons",
            off: !pages[0],
            onChoose: () => onAdd({ keys: [{ tap: { page: pages[0].id } }] }),
          },
        ]
      : []),
    {
      id: "screen",
      title: "Show another screen",
      off: !screens[0],
      onChoose: () => onAdd({ screen: screens[0].value }),
    },
    ...(isCard ? [{ id: "full", title: "Full screen", onChoose: () => onAdd({ full: 0 }) }] : []),
    ...(first === undefined
      ? []
      : [
          {
            id: "remember",
            title: "Change what the widget remembers",
            onChoose: () => onAdd({ remember: { [first]: memory[first] as Word } }),
          },
        ]),
  ];
  return (
    <>
      {isItself ? (
        // Everything else needs somebody there.
        <Button ref={button} icon="plus" onClick={() => setBy(button.current ?? undefined)}>
          {title}
        </Button>
      ) : (
        <MenuButton ref={button} icon="plus" label={title} items={items}>
          {title}
        </MenuButton>
      )}
      {by && (
        <CommandList
          by={by}
          onChoose={({ name, about }) => (name === START ? setStarting(true) : onAdd(begin(name, about)))}
          onClose={() => setBy(undefined)}
        />
      )}
      {isStarting && (
        <ProgramChooser
          onClose={() => setStarting(false)}
          onChoose={(id) => {
            setStarting(false);
            onAdd({ do: START, with: { [PROGRAM]: id } });
          }}
        />
      )}
    </>
  );
}

interface Props {
  /** What does this, such as "On a tap". */
  label: string;
  value: Actions | undefined;
  /** What is so when nothing is chosen, in a sentence. */
  none?: string;
  /** There has to be something: the last one can't be taken away. */
  isNeeded?: boolean;
  /** So many times it opened more keys already. */
  depth?: number;
  onChange: (change: Change, how?: How) => void;
}

/** What a touch does: one thing, or several that follow each other. It stands in a FormProvider. */
export function ActionChooser({ label, value, none, isNeeded, depth = 0, onChange }: Props) {
  const around = useFormAround();
  const steps = stepsOf(value);
  if (!steps)
    return (
      <Kept onAway={isNeeded ? undefined : () => onChange(() => undefined)}>
        {actionInWords(value as Actions, around)}
      </Kept>
    );
  return (
    <div className={styles.action}>
      {steps.length === 0 && none && <small>{none}</small>}
      <Ordered
        label={label}
        items={steps}
        say={(step) => ({ title: stepInWords(step, around, kindOf(step) !== undefined) })}
        // Another command brings other words with it.
        isChanged={(before, now) => kindOf(before, depth) !== undefined && kindOf(before, depth) === kindOf(now, depth)}
        least={isNeeded ? 1 : 0}
        onChange={(change) => onChange(changed(change))}
        inside={(step, at) => (
          <StepFields
            step={step}
            depth={depth}
            onValue={(next, how) =>
              onChange(changed(changeItem(step, at, next)), { ...how, as: how?.as && `${at} ${how.as}` })
            }
          />
        )}
      >
        {(open) =>
          steps.length < MOST.steps && (
            <AddStep
              title={steps.length === 0 ? "Choose action" : "Next action"}
              depth={depth}
              onAdd={(step) => {
                onChange(changed((all) => [...all, step]));
                open();
              }}
            />
          )
        }
      </Ordered>
    </div>
  );
}
