import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Look } from "../../../engine/values/readers.ts";
import type { Alert, AlertLook } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { LONGEST } from "../../files/names.ts";
import { useFormAround, useRead } from "../../form/around.tsx";
import { useUnsaved } from "../../frame/unsaved.tsx";
import { useTell } from "../../pick/condition/condition.tsx";
import { first, nowOf } from "../../pick/condition/sentence.ts";
import { ValueButton } from "../../pick/value/button.tsx";
import { useValues } from "../../pick/value/now.ts";
import { isFor, isUnsaid, type OnAlert } from "./changes.ts";
import { AlertEditor } from "./editor.tsx";
import styles from "./new.module.css";
import { useAllowed } from "./notice.tsx";
import { useSentence } from "./overview.tsx";
import { NOTIFICATION, READY } from "./ready.ts";

interface Props {
  usual: AlertLook | undefined;
  /** Whether it was added. */
  onAdd: (alert: Omit<Alert, "id">) => void;
  onClose: () => void;
}

/** What it is about first, then all of it. It is only here until it is added: half an alert would be on a display. */
export function NewAlert({ usual, onAdd, onClose }: Props) {
  const [alert, setAlert] = useState<Alert>();
  const [names, onNames] = useState<string[]>([]);
  const { allow } = useAllowed();
  const box = useRef<HTMLElement>(null);
  const isBegun = alert !== undefined;
  const added = useUnsaved("alert", () => isBegun);
  // biome-ignore lint/correctness/useExhaustiveDependencies: what was pressed is gone, and the keys go on in what came.
  useLayoutEffect(() => {
    box.current?.focus();
    box.current?.scrollIntoView({ block: "nearest" });
  }, [isBegun]);
  const begin = (start: Omit<Alert, "id">) => setAlert({ id: "new", ...start } as Alert);
  const isOpen = alert?.notice !== undefined && isUnsaid(alert.notice);
  const change = (next: OnAlert) => setAlert((now) => now && (next(now) ?? now));
  return (
    <section ref={box} className={styles.new} aria-label="New alert" tabIndex={-1} data-help="alerts/make-one">
      <h2>New alert</h2>
      {alert ? (
        <>
          <AlertEditor {...{ alert, usual }} waiting={{ names, onNames }} onChange={change} />
          <Buttons>
            <Button
              kind="main"
              disabled={isOpen}
              onClick={() => {
                const { id: _, ...rest } = alert;
                added();
                for (const name of names) if (alert.notice && isFor(alert.notice, name)) allow(name);
                onAdd(rest);
              }}
            >
              Add the alert
            </Button>
            <Button onClick={onClose}>Cancel</Button>
            {isOpen && <small>Say first which programs it is for.</small>}
          </Buttons>
        </>
      ) : (
        <>
          <Starts onBegin={begin} />
          <Buttons>
            <Button onClick={onClose}>Cancel</Button>
          </Buttons>
        </>
      )}
    </section>
  );
}

/** Milliseconds in which the server says what a value is. */
const SOON = 800;

/** How each of the ready ones stands before it is added: none begins with a warning, or waits for something that isn't there, unsaid. */
function useReady() {
  const { names } = useFormAround();
  const sentence = useSentence();
  const values = useValues();
  const [isLate, setLate] = useState(false);
  useEffect(() => {
    const timer = setTimeout(setLate, SOON, true);
    return () => clearTimeout(timer);
  }, []);
  const read = useCallback(
    (look: Look) => {
      const get = (name: string) => names.get(names.whole(name)(look), look) ?? undefined;
      const all = values.map(({ id }) => id);
      return READY.flatMap(({ make, ...one }) => {
        const start = make(all, (name) => get(name) !== undefined);
        if (!start) return [];
        return [{ ...one, start, now: nowOf(start.when, get) }];
      });
    },
    [names, values],
  );
  return useRead(read).map(({ now, ...one }) => {
    const words = [sentence({ ...one.start, until: undefined })];
    if (now === "yes") words.push("True now");
    if (now === "unknown" && isLate) words.push("Can't come now: nobody says what that is");
    return { ...one, about: words.join(". ") };
  });
}

function Starts({ onBegin }: { onBegin: (start: Omit<Alert, "id">) => void }) {
  const tell = useTell();
  const ready = useReady();
  const about = (value: string) => {
    const sort = tell.sort(value);
    onBegin({
      title: tell.name(value).slice(0, LONGEST),
      severity: "warning",
      when: first(value, sort, tell.over(value)),
      ...(sort === "switch" ? {} : { text: "{alert.value}" }),
    });
  };
  const tile = (id: string, title: string, words: string, start: Omit<Alert, "id">) => (
    <li key={id}>
      <button type="button" onClick={() => onBegin(start)}>
        <b>{title}</b>
        <small>{words}</small>
      </button>
    </li>
  );
  return (
    <>
      <p>What should it watch? You can change all of it before you add it.</p>
      <div className={styles.first}>
        <Icon name="sources" />
        <span>
          <b>A value</b>
          <small>Anything Sidegrid knows, such as a temperature</small>
        </span>
        <ValueButton label="Choose a value" chosen="" onChoose={about} />
      </div>
      <h3>Or begin with one of these</h3>
      <ul className={styles.tiles}>
        {ready.map(({ id, title, about, start }) => tile(id, title, about, start))}
        {tile("notice", "A notification of Windows", "Of the programs you allow", NOTIFICATION)}
      </ul>
    </>
  );
}
