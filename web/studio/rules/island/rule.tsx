import { lazy, Suspense, useState } from "react";
import type { AnyIcon, IslandRule } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Text } from "../../../ui/field.tsx";
import { NumberField } from "../../../ui/number.tsx";
import type { How } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { LONGEST as LONGEST_TITLE } from "../../files/names.ts";
import { useFormAround } from "../../form/around.tsx";
import { TYPED } from "../../form/controls.tsx";
import { Draft } from "../../form/draft.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { GONE } from "../../form/settings.ts";
import { ActionChooser } from "../../pick/action/action.tsx";
import { wrongIn } from "../../pick/braces.ts";
import { type Change, ConditionChooser } from "../../pick/condition/condition.tsx";
import { IconChoice } from "../../pick/icon/icon.tsx";
import { ValueButton } from "../../pick/value/button.tsx";
import { isMoment } from "../alerts/asks.ts";
import { NotOfDisplay } from "./asked.tsx";
import { type OnRule, setSeconds, setWhen } from "./changes.ts";
import styles from "./island.module.css";
import type { Looked } from "./preview.tsx";

/** The widget builder's parts come with it, so only once somebody wants them. */
const OpenFields = lazy(() => import("./open.tsx"));

/** As long as its text can be, and the seconds of each. */
const [LONGEST_TEXT, LONGEST_FOR, LONGEST_SHOWN] = [400, 3600, 600];

export interface RuleProps {
  rule: IslandRule;
  /** Such as `mine/desk`. */
  name: string;
  onRule: (change: OnRule, how?: How) => void;
  onLooked: (looked: Partial<Looked>) => void;
}

/** All of one rule. What is rare is folded away. */
export function RuleEditor({ rule, name, onRule, onLooked }: RuleProps) {
  const { icon, open, tap, hold, seconds } = rule;
  const isShort = isMoment(rule);
  const [typed, setTyped] = useState<string>();
  return (
    <>
      <Line isTall label="Name">
        <Text
          value={typed ?? rule.title}
          maxLength={LONGEST_TITLE}
          onChange={({ target }) => {
            setTyped(target.value);
            const next = target.value.trim();
            if (next) onRule((now) => ({ ...now, title: next }), { as: "title", isTyped: true });
          }}
          onBlur={() => setTyped(undefined)}
        />
      </Line>
      <When {...{ rule, onRule }} />
      <Show {...{ rule, onRule }} />
      <Line isWide label="Icon before it">
        <IconChoice
          value={icon ?? ""}
          none="None"
          letters={rule.title}
          onValue={(next, isTyped) =>
            onRule((now) => put(now, "icon", (next || undefined) as AnyIcon | undefined), {
              as: isTyped ? "icon" : undefined,
              isTyped,
            })
          }
        />
      </Line>
      <Line
        label="Shown for, in seconds"
        hint={isShort ? "It is over at once, so it has to say how long." : "Left empty: as long as it is so."}
        onReset={seconds === undefined || isShort ? undefined : () => onRule(setSeconds(undefined))}
      >
        <NumberField
          value={seconds}
          placeholder={isShort ? undefined : "Always"}
          min={1}
          max={LONGEST_SHOWN}
          onValue={(next) => onRule(setSeconds(next), { as: "seconds" })}
        />
      </Line>
      <Fold id="island.open" title="What it looks like when it is open">
        <Suspense>
          <OpenFields {...{ rule, name, onRule, onLooked }} />
        </Suspense>
      </Fold>
      <Fold
        id="island.does"
        title="What a touch does, and waiting"
        changed={[tap, hold, isShort ? undefined : rule.for].filter((one) => one !== undefined).length}
      >
        <Does {...{ rule, onRule }} on="tap" label={open ? "On a tap while it is open" : "On a tap"} />
        <Does {...{ rule, onRule }} on="hold" label="When a finger stays on it" />
        {(!isShort || rule.for !== undefined) && (
          <Line
            label="Only once it has been so for, in seconds"
            onReset={rule.for === undefined ? undefined : () => onRule((now) => put(now, "for", undefined))}
          >
            <NumberField
              value={rule.for ?? 0}
              min={0}
              max={LONGEST_FOR}
              onValue={(next) =>
                next !== undefined && onRule((now) => put(now, "for", next || undefined), { as: "for" })
              }
            />
          </Line>
        )}
      </Fold>
    </>
  );
}

type Part = Pick<RuleProps, "rule" | "onRule">;

/** A rule always has a condition: taken away, it stays in the file until there is another one. */
function When({ rule, onRule }: Part) {
  const [isAway, setAway] = useState(false);
  const set = (next: Change, how?: How) => {
    if (!isAway && next(rule.when) === undefined) return setAway(true);
    setAway(false);
    onRule(
      (now) => {
        const when = next(isAway ? undefined : now.when);
        return when === GONE || when === undefined ? undefined : setWhen(when)(now);
      },
      how && { ...how, as: how.as && `when ${how.as}` },
    );
  };
  return (
    <Line isTall label="When">
      <NotOfDisplay>
        <ConditionChooser
          value={isAway ? undefined : rule.when}
          none="The rule stays as it is until you choose another value."
          isMoment
          isPart
          onChange={set}
        />
      </NotOfDisplay>
      {isAway && <Button onClick={() => setAway(false)}>Keep it as it is</Button>}
    </Line>
  );
}

function Show({ rule: { show }, onRule }: Part) {
  const { names } = useFormAround();
  const set = (next: string, how?: How) => onRule((now) => ({ ...now, show: next }), how);
  return (
    <Line isTall label="It says">
      <div className={styles.fields}>
        <Draft
          value={show}
          maxLength={LONGEST_TEXT}
          wrong={(typed) => wrongIn(typed, (name) => names.about(name) !== undefined)}
          onValue={(next) => set(next, { ...TYPED, as: "show" })}
        />
        <div>
          <ValueButton
            label="Add a value"
            chosen=""
            onChoose={(name) => {
              const next = `${show}${show && !show.endsWith(" ") ? " " : ""}{${name}}`;
              if (next.length <= LONGEST_TEXT) set(next);
            }}
          />
        </div>
      </div>
    </Line>
  );
}

function Does({ rule, on, label, onRule }: Part & { on: "tap" | "hold"; label: string }) {
  return (
    <Line isTall label={label}>
      <ActionChooser
        label={label}
        value={rule[on]}
        none="Nothing."
        onChange={(change, how) =>
          onRule(
            (now) => {
              const next = change(now[on]);
              return next === GONE ? undefined : put(now, on, next as IslandRule[typeof on]);
            },
            { ...how, as: how?.as && `${on} ${how.as}` },
          )
        }
      />
    </Line>
  );
}
