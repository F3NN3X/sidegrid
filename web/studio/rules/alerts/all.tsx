import type { Alert, Alerts } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Text } from "../../../ui/field.tsx";
import { Switch } from "../../../ui/switch.tsx";
import type { Doc } from "../../files/document.ts";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import styles from "./alerts.module.css";
import { setQuiet } from "./changes.ts";
import { LookFields } from "./look.tsx";
import { Programs, useAllowed } from "./notice.tsx";

const EXAMPLE: Alert = {
  id: "example",
  title: "An alert",
  severity: "warning",
  text: "This is what one looks like",
};
const NIGHT = { from: "22:00", to: "07:00" };
const SHOWN = [
  { value: "danger", title: "Only danger" },
  { value: "warning", title: "Warnings and danger" },
  { value: "info", title: "All" },
];

/** What is so for all alerts. */
export function ForAll({ doc, file }: { doc: Alerts; file: Doc<Alerts> }) {
  const { quiet, look, alerts } = doc;
  const { apps, every } = useAllowed();
  const hasNotices = every || apps.length > 0 || alerts.some(({ notice }) => notice);
  const time = (key: "from" | "to") => (
    <Text
      type="time"
      aria-label={key === "from" ? "Quiet from" : "Quiet until"}
      value={quiet?.[key] ?? ""}
      onChange={({ target }) =>
        // Half a time is none, and stays in the field.
        target.value &&
        file.change((now) => now.quiet && setQuiet({ ...now.quiet, [key]: target.value })(now), { as: key })
      }
    />
  );
  return (
    <div className={styles.editor} data-help="alerts/for-all-alerts">
      <Fold id="alerts.look" title="How alerts look" changed={Object.keys(look ?? {}).length}>
        <p className={styles.dim}>For each alert that says nothing else.</p>
        <LookFields alert={EXAMPLE} look={look} onChange={(change, how) => file.change(change, how)} />
      </Fold>
      <Fold id="alerts.quiet" title="Quiet hours" changed={quiet ? 1 : 0}>
        <Line
          label="Keep quiet at night"
          hint="What comes then is in the history. What still holds afterwards is shown then."
        >
          <Switch checked={quiet !== undefined} onChange={() => file.change(setQuiet(quiet ? undefined : NIGHT))} />
        </Line>
        {quiet && (
          <>
            <Line label="From">{time("from")}</Line>
            <Line label="Until">{time("to")}</Line>
            <Line isWide label="Still shown">
              <Choice
                options={SHOWN}
                value={quiet.severity ?? "danger"}
                onChange={({ target }) =>
                  file.change(
                    (now) => now.quiet && setQuiet({ ...now.quiet, severity: target.value as Alert["severity"] })(now),
                  )
                }
              />
            </Line>
          </>
        )}
      </Fold>
      {hasNotices && (
        <Fold id="alerts.programs" title="Programs whose notifications are read">
          <Programs />
        </Fold>
      )}
    </div>
  );
}
