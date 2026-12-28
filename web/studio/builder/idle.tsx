import { Group } from "../../ui/details.tsx";
import type { How } from "../files/document.ts";
import { put } from "../files/fields.ts";
import { Line } from "../form/line.tsx";
import { GONE } from "../form/settings.ts";
import { ConditionChooser } from "../pick/condition/condition.tsx";
import { LONGEST } from "../pick/part/limits.ts";
import { Template } from "../pick/template.tsx";
import styles from "./panel.module.css";
import type { Work } from "./work.ts";

const USUAL = "Nothing to show now";

interface Props {
  work: Work;
  /** The sizes show it, as long as one of its fields has the focus. */
  onShow: (isShown: boolean) => void;
}

/** What the widget waits for, and what it says until that is there. */
export function Nothing({ work: { widget, change }, onShow }: Props) {
  const { needs, idle, hint } = widget;
  const say = (key: "idle" | "hint", label: string, about: string) => (
    <Line label={label} hint={about} isTall>
      <Template
        value={widget[key] ?? ""}
        maxLength={LONGEST.text}
        onFocus={() => onShow(true)}
        // Its own blur is what forgets something half typed.
        onBlurCapture={() => onShow(false)}
        onValue={(next) => change((now) => put(now, key, next || undefined), TYPED(key))}
      />
    </Line>
  );
  return (
    <Group title="Empty state">
      <Line label="Wait for" isTall>
        <ConditionChooser
          value={needs}
          none="Always show widget parts."
          onChange={(to, how) =>
            change((now) => {
              const next = to(now.needs);
              if (next === GONE) return undefined;
              const waits = put(now, "needs", next);
              // Without words the checker lets nothing wait.
              return next && !waits.idle ? { ...waits, idle: USUAL } : waits;
            }, how)
          }
        />
      </Line>
      {(needs || idle || hint) && (
        <>
          {say("idle", "Waiting message", "Focus this field to preview the message at each size.")}
          {say("hint", "Suggested action", "Optional text below the message.")}
          {!needs && <small className={styles.about}>Only shown while waiting for data.</small>}
        </>
      )}
    </Group>
  );
}

const TYPED = (as: string): How => ({ as, isTyped: true });
