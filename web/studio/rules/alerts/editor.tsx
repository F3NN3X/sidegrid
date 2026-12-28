import { useLayoutEffect, useRef, useState } from "react";
import type { Alert, AlertLook } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Text } from "../../../ui/field.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Segments } from "../../../ui/segments.tsx";
import type { How } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { LONGEST as LONGEST_TITLE } from "../../files/names.ts";
import { useFormAround } from "../../form/around.tsx";
import { TYPED } from "../../form/controls.tsx";
import { Draft } from "../../form/draft.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { GONE } from "../../form/settings.ts";
import { wrongIn } from "../../pick/braces.ts";
import { type Change, ConditionChooser } from "../../pick/condition/condition.tsx";
import { asked } from "../../pick/condition/sentence.ts";
import { ValueButton } from "../../pick/value/button.tsx";
import styles from "./alerts.module.css";
import { isMoment, otherLimit } from "./asks.ts";
import type { OnAlert } from "./changes.ts";
import { LookFields } from "./look.tsx";
import { NoticeFields, type Waiting } from "./notice.tsx";
import { LONGEST, MoreFields, Readers, setIn } from "./reach.tsx";
import { NOTICE_WORDS, OWN_WORDS, useExample, useWords } from "./said.ts";
import { Warned } from "./warned.tsx";
import { SEVERITIES } from "./word.ts";

/** As long as its text can be. */
const LONGEST_TEXT = 400;

interface Props {
  alert: Alert;
  /** How alerts look that say nothing of it. */
  usual: AlertLook | undefined;
  /** It is a new one: the programs that are allowed with it. */
  waiting?: Waiting;
  onChange: (change: OnAlert, how?: How) => void;
}

/** All of one alert, saved or not yet. What is rare is folded away. */
export function AlertEditor({ alert, usual, waiting, onChange }: Props) {
  const { severity, notice, look } = alert;
  return (
    <div className={styles.editor}>
      <div className={styles.part}>
        <Line isTall label="Name">
          <TitleField {...{ alert, onChange }} />
        </Line>
        <Line isTall label="How serious it is">
          <Segments
            options={SEVERITIES}
            value={severity}
            onValue={(next) => onChange((now) => ({ ...now, severity: next }))}
          />
        </Line>
      </div>
      <div className={styles.part}>
        {notice ? <NoticeFields {...{ alert, waiting, onChange }} /> : <WhenFields {...{ alert, onChange }} />}
        <Warned alert={alert} />
      </div>
      <div className={styles.part}>
        <TextField {...{ alert, onChange }} />
        <Readers alert={alert} />
      </div>
      <Fold id="alert.look" title="How it looks" changed={Object.keys(look ?? {}).length}>
        <LookFields {...{ alert, look, usual, onChange }} />
      </Fold>
      <Fold id="alert.more" title="More" changed={setIn(alert)}>
        <MoreFields {...{ alert, onChange }} />
      </Fold>
    </div>
  );
}

type Part = Omit<Props, "usual" | "waiting">;

/** What is typed stands there until the field is left, and then the name as it is saved. An empty one isn't: the one before it stays. */
function TitleField({ alert, onChange }: Part) {
  const [typed, setTyped] = useState<string>();
  return (
    <Text
      value={typed ?? alert.title}
      maxLength={LONGEST_TITLE}
      onChange={({ target }) => {
        setTyped(target.value);
        const next = target.value.trim();
        if (next) onChange((now) => ({ ...now, title: next }), { as: "title", isTyped: true });
      }}
      onBlur={() => setTyped(undefined)}
    />
  );
}

function WhenFields({ alert, onChange }: Part) {
  const { when, until } = alert;
  const [isAway, setAway] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const isAdded = useRef(false);
  useLayoutEffect(() => {
    if (!isAdded.current) return;
    isAdded.current = false;
    box.current?.querySelector("input")?.select();
  });
  /** An alert always has what it waits for: taken away, it stays in the file until there is another one. */
  const setWhen = (next: Change, how?: How) => {
    if (!isAway && next(when) === undefined) return setAway(true);
    setAway(false);
    onChange(
      (now) => {
        const other = next(isAway ? undefined : now.when);
        return other === GONE || other === undefined ? undefined : { ...now, when: other };
      },
      how && { ...how, as: how.as && `when ${how.as}` },
    );
  };
  const setUntil = (next: Change, how?: How) =>
    onChange(
      (now) => {
        const other = next(now.until);
        return other === GONE ? undefined : put(now, "until", other);
      },
      how && { ...how, as: how.as && `until ${how.as}` },
    );
  const other = until === undefined ? otherLimit(when) : undefined;
  // What is only true for a moment can't last, and is never over.
  const lasts = !isMoment(alert);
  return (
    <div className={styles.fields}>
      <Line isTall label="Warn me when">
        <ConditionChooser
          value={isAway ? undefined : when}
          none="The alert stays as it is until you choose another value."
          isMoment
          isPart
          onChange={setWhen}
        />
        {isAway && <Button onClick={() => setAway(false)}>Keep it as it is</Button>}
      </Line>
      {(lasts || alert.for !== undefined) && (
        <Line
          label="Once that has been so for, in seconds"
          onReset={alert.for === undefined ? undefined : () => onChange((now) => put(now, "for", undefined))}
        >
          <NumberField
            value={alert.for ?? 0}
            min={0}
            max={LONGEST}
            onValue={(next) => next !== undefined && onChange((now) => put(now, "for", next), { as: "for" })}
          />
        </Line>
      )}
      {(lasts || until !== undefined) && (
        <Line isTall label="Until">
          <div ref={box} className={styles.fields}>
            {other && (
              <div>
                <Button
                  icon="plus"
                  onClick={() => {
                    isAdded.current = true;
                    setUntil(() => other);
                  }}
                >
                  {asked(other)?.ask === "below"
                    ? "Until it is under another number"
                    : "Until it is over another number"}
                </Button>
              </div>
            )}
            <ConditionChooser value={until} none="It is over as soon as that isn't so any more." onChange={setUntil} />
          </div>
        </Line>
      )}
    </div>
  );
}

const WORDS: Record<string, string> = {
  "alert.value": "Its value",
  "alert.cause": "What is wrong",
  "notice.app": "The program",
  "notice.title": "The title",
  "notice.text": "The text",
};

function TextField({ alert, onChange }: Part) {
  const { names } = useFormAround();
  const { text = "", notice, title } = alert;
  const words = notice ? NOTICE_WORDS : ["alert.value", "alert.cause"];
  const wrong = (typed: string) =>
    wrongIn(
      typed,
      (name) => OWN_WORDS.includes(name) || (notice && NOTICE_WORDS.includes(name)) || names.about(name) !== undefined,
    );
  const said = useWords()(useExample(alert).text);
  const empty = said === title ? "Left empty: only its name." : `Left empty, it says: ${said}`;
  const set = (next: string, how?: How) => onChange((now) => put(now, "text", next || undefined), how);
  const add = (name: string) => {
    const next = `${text}${text && !text.endsWith(" ") ? " " : ""}{${name}}`;
    if (next.length <= LONGEST_TEXT) set(next);
  };
  return (
    <div className={styles.fields}>
      <Line
        isTall
        label="What it says under its name"
        hint={text === "" ? empty : text.includes("{") ? `Now it says: ${said}` : undefined}
      >
        <Draft
          value={text}
          wrong={wrong}
          placeholder={title}
          maxLength={LONGEST_TEXT}
          onValue={(next) => set(next, { ...TYPED, as: "text" })}
        />
      </Line>
      <div className={styles.adds}>
        {words.map((name) => (
          <Button key={name} icon="plus" onClick={() => add(name)}>
            {WORDS[name]}
          </Button>
        ))}
        <ValueButton label="Another value" chosen="" onChoose={add} />
      </div>
    </div>
  );
}
