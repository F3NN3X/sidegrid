import { type FormEvent, useEffect, useId, useState, useSyncExternalStore } from "react";
import type { Alert, WirePrograms } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Tick } from "../../../ui/switch.tsx";
import type { How } from "../../files/document.ts";
import { orNone, put } from "../../files/fields.ts";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { Line } from "../../form/line.tsx";
import { Hold } from "../../frame/open/hold.tsx";
import { theLive } from "../../live.ts";
import { ask } from "../../server.ts";
import alerts from "./alerts.module.css";
import {
  has,
  isFor,
  isForAny,
  isUnsaid,
  NONE,
  type OnAlert,
  setFor,
  setForAny,
  setNotice,
  showingAny,
  without,
} from "./changes.ts";
import styles from "./programs.module.css";

/** As many programs as can be allowed, and as long as the name of one can be. */
const [MOST, LONGEST] = [60, 80];

/** Whose notifications Sidegrid may read. It reads none of any other, and none at all until there is one here. */
export function useAllowed() {
  const { file, ...state } = useFile("settings");
  const { apps = [], every = false } = state.doc?.notices ?? {};
  const set = (change: (apps: readonly string[]) => string[]) =>
    file.change((doc) => {
      const next = change(doc.notices?.apps ?? []);
      return put(doc, "notices", orNone(put(doc.notices ?? {}, "apps", next.length > 0 ? next : undefined)));
    });
  /** Of every program, or of those in the list again. */
  const setEvery = (isOn: boolean) =>
    file.change((doc) => put(doc, "notices", orNone(put(doc.notices ?? {}, "every", isOn || undefined))));
  return {
    apps,
    every,
    setEvery,
    isThere: state.doc !== undefined,
    trouble: troubleOf(state),
    allow: (name: string) => set((now) => (has(now, name) ? [...now] : [...now, name])),
    forbid: (name: string) => set((now) => without(now, name)),
  };
}

/** The same for an alert that isn't saved yet: what is allowed for it waits with it, so nothing stays when it is given up. */
export interface Waiting {
  names: readonly string[];
  onNames: (names: string[]) => void;
}

const listed = new Intl.ListFormat("en", { type: "conjunction" });

/** What Windows says to it. Only asked by the server, and only once a program is allowed. */
export function Access() {
  const live = theLive();
  const state = useSyncExternalStore(live.onStates, () => live.sources().notices);
  return state?.state === "stopped" ? (
    <Note kind="alert">{state.say ?? "Windows' notifications can't be read."}</Note>
  ) : null;
}

/** Every program at once. Whoever wants that holds it: a message of any of them can be read on the displays then. */
function Every({ every, setEvery, isThere }: Pick<ReturnType<typeof useAllowed>, "every" | "setEvery" | "isThere">) {
  if (every)
    return (
      <div className={styles.every}>
        <span>
          <b>Every program</b>
          <small>Sidegrid reads the notifications of all of them, those you install later too.</small>
        </span>
        <Button onClick={() => setEvery(false)}>Only those I allow</Button>
      </div>
    );
  return (
    <div className={styles.every}>
      <span>
        <b>Every program</b>
        <small>
          Then what any program says in a notification can be read on your displays, such as private messages and codes
          to sign in.
        </small>
      </span>
      <Hold onHeld={() => setEvery(true)} disabled={!isThere} again="Press again to allow every program">
        Hold to allow
      </Hold>
    </div>
  );
}

/** What the programs are called that run here, to choose from while a name is typed. */
function useRunning(): string[] {
  const [titles, setTitles] = useState<string[]>([]);
  useEffect(() => {
    let isOver = false;
    ask("/api/programs")
      .then(async (answer) => {
        const { programs } = (await answer.json()) as WirePrograms;
        if (!isOver) setTitles([...new Set(programs.map(({ title }) => title))]);
      })
      // Then there is nothing to choose from, and it is typed.
      .catch(() => {});
    return () => {
      isOver = true;
    };
  }, []);
  return titles;
}

interface ProgramsProps {
  /** Which of them it is for is chosen here too. */
  alert?: Alert;
  /** It is a new alert. */
  waiting?: Waiting;
  onChange?: (change: OnAlert) => void;
}

/** The programs that are allowed, and one more. */
export function Programs({ alert, waiting, onChange }: ProgramsProps) {
  const saved = useAllowed();
  const { doc = NONE } = useFile("alerts", undefined, NONE);
  const { isThere, trouble } = saved;
  const waits = waiting?.names.filter((name) => !has(saved.apps, name)) ?? [];
  const apps = [...saved.apps, ...waits];
  const isNew = waiting !== undefined;
  const allow = (name: string) => {
    if (!waiting) saved.allow(name);
    else if (!has(apps, name)) waiting.onNames([...waits, name]);
  };
  const forbid = (name: string) => (has(waits, name) ? waiting?.onNames(without(waits, name)) : saved.forbid(name));
  const [typed, setTyped] = useState("");
  const running = useRunning();
  const known = useId();
  const { notice } = alert ?? {};
  const isOpen = isNew && notice !== undefined && isUnsaid(notice);
  const isAny = notice !== undefined && isForAny(notice) && !isOpen;
  // The one that is open is the same object as in the list.
  const others = showingAny(
    doc.alerts.filter((one) => one !== alert),
    typed.trim(),
  ).map(({ title }) => `“${title}”`);
  const more = [...(notice?.apps ?? []), ...(notice?.without ?? [])].filter((name) => !has(apps, name));
  const add = (event: FormEvent) => {
    event.preventDefault();
    const name = typed.trim();
    if (!name) return;
    // With every program allowed there is none to allow: it only says whether this alert is for it.
    onChange?.(setFor(name, !(saved.every && isAny), isNew));
    if (!saved.every) allow(name);
    setTyped("");
  };
  return (
    <div className={styles.programs}>
      {apps.length === 0 && !saved.every && (
        <Note>
          Sidegrid reads no notification of Windows' until you say of which programs. What such a notification says can
          then be read on your displays.
        </Note>
      )}
      {(saved.apps.length > 0 || saved.every) && <Access />}
      {notice && (
        <div>
          <Segments
            label="Which programs"
            options={[
              {
                value: "these",
                title: "Only these",
                off: isAny && !isNew && !apps.some((name) => isFor(notice, name)),
              },
              { value: "any", title: saved.every ? "Any program" : "Any you allow" },
            ]}
            value={isAny ? "any" : "these"}
            onValue={(next) => onChange?.(setForAny(next === "any", apps, isNew))}
          />
        </div>
      )}
      {isAny && !saved.every && <small>Also those you allow later, for another alert too.</small>}
      {apps.length + more.length > 0 && (
        <ul aria-label="Programs">
          {[...apps, ...more].map((name) => (
            <li key={name}>
              {notice ? (
                <Tick
                  checked={!isOpen && isFor(notice, name)}
                  disabled={notice.apps?.length === 1 && isFor(notice, name)}
                  onChange={({ target }) => onChange?.(setFor(name, target.checked, isNew))}
                >
                  {name}
                </Tick>
              ) : (
                <span>{name}</span>
              )}
              {has(waits, name) && notice && isFor(notice, name) && <small>Read once you add the alert</small>}
              {has(apps, name) || saved.every ? (
                has(apps, name) && (
                  <Button
                    kind="bare"
                    icon="close"
                    tip={`Read nothing of ${name} any more, for no alert`}
                    onClick={() => forbid(name)}
                  />
                )
              ) : (
                <>
                  <small>Not read</small>
                  <Button aria-label={`Let Sidegrid read ${name}`} disabled={!isThere} onClick={() => allow(name)}>
                    Allow
                  </Button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      {(notice || !saved.every) && (
        <form onSubmit={add}>
          <Field
            label={!saved.every ? "Another program" : isAny ? "A program to leave out" : "A program to choose"}
            hint={[
              "Its name as it stands over its notifications in Windows.",
              ...(others.length > 0 && !saved.every
                ? [
                    `${listed.format(others)} ${others.length > 1 ? "show" : "shows"} every allowed program, so this one too.`,
                  ]
                : []),
            ].join(" ")}
          >
            <Text
              value={typed}
              maxLength={LONGEST}
              list={known}
              disabled={!isThere || (apps.length >= MOST && !saved.every)}
              onChange={({ target }) => setTyped(target.value)}
            />
            <Button type="submit" disabled={typed.trim() === ""}>
              {!saved.every ? "Allow" : isAny ? "Leave out" : "Choose"}
            </Button>
          </Field>
          <datalist id={known}>
            {running.map((title) => (
              <option key={title} value={title} />
            ))}
          </datalist>
        </form>
      )}
      <Every {...saved} />
      {trouble && <Note kind="alert">{trouble}</Note>}
    </div>
  );
}

interface FieldsProps extends Pick<ProgramsProps, "waiting"> {
  alert: Alert;
  onChange: (change: OnAlert, how?: How) => void;
}

/** Which notifications it is about. */
export function NoticeFields({ alert, waiting, onChange }: FieldsProps) {
  return (
    <div className={alerts.fields} data-help="alerts/a-notification-of-windows">
      <Line isTall label="Warn me of a notification of">
        <Programs {...{ alert, waiting, onChange }} />
      </Line>
      <Line isTall label="Only when it says" hint="A word in its title or its text. Left empty: any.">
        <Text
          value={alert.notice?.has ?? ""}
          maxLength={120}
          onChange={({ target }) => onChange(setNotice("has", target.value || undefined), { as: "has", isTyped: true })}
        />
      </Line>
    </div>
  );
}
