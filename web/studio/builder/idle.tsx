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
    <Group title="When there is nothing">
      <Line label="It waits until" isTall>
        <ConditionChooser
          value={needs}
          none="It waits for nothing, and always shows its parts."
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
          {say("idle", "What it says until then", "While you are in this field, the sizes show it.")}
          {say("hint", "What to do about it", "A smaller line under it. It can be empty.")}
          {!needs && <small className={styles.about}>It is only said once the widget waits for something.</small>}
        </>
      )}
    </Group>
  );
}

const TYPED = (as: string): How => ({ as, isTyped: true });
