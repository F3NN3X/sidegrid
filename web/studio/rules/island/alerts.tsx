import type { Alert, Alerts, Island } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { Line } from "../../form/line.tsx";
import { go } from "../../frame/address.ts";
import { colorOf } from "../alerts/word.ts";
import { FIRST, isUsual, setOne } from "./changes.ts";
import styles from "./island.module.css";
import type { Fields } from "./island.tsx";

/** The most seconds an alert can stay open. */
const LONGEST = 600;

/** The alerts whose look is the island, on this screen. What an alert doesn't say is as for all of them. */
export const comeTo = ({ alerts, look: usual }: Alerts, screen: string): Alert[] =>
  alerts.filter(({ look, screens }) => {
    const style = look?.style ?? usual?.style ?? "auto";
    return (style === "auto" || style === "island") && (!screens || (screens as string[]).includes(screen));
  });

interface Props extends Fields {
  /** Undefined: nobody can say. */
  alerts: readonly Alert[] | undefined;
  isAllOff: boolean;
}

/** What it does with alerts, and which come here. */
export function AlertsPart({ island, onIsland, alerts, isAllOff }: Props) {
  const { group = FIRST.group, close = FIRST.close } = island;
  const set = <K extends keyof Island>(key: K, value: Island[K] | undefined, as?: string) =>
    onIsland(setOne(key, value), as === undefined ? undefined : { as });
  return (
    <div className={styles.fields}>
      {alerts?.length === 0 && <p className={styles.dim}>No alert comes here yet.</p>}
      {alerts && alerts.length > 0 && (
        <ul className={styles.alerts} aria-label="Alerts that come here">
          {alerts.map(({ id, title, severity, off }) => (
            <li key={id}>
              <button type="button" onClick={() => go("rules", "alerts", id)}>
                <Dot state={off || isAllOff ? "none" : colorOf(severity)} />
                <span>{title}</span>
                {(off || isAllOff) && <small>Off</small>}
              </button>
            </li>
          ))}
        </ul>
      )}
      <div>
        <Button onClick={() => go("rules", "alerts")}>{alerts?.length === 0 ? "Make an alert" : "All alerts"}</Button>
      </div>
      <Line
        label="One that waits for somebody closes after, in seconds"
        hint="Then it is a small mark until it is over. 0: it stays open."
        onReset={isUsual(island, "close") ? undefined : () => set("close", undefined)}
      >
        <NumberField
          value={close}
          min={0}
          max={LONGEST}
          onValue={(next) => next !== undefined && set("close", next, "close")}
        />
      </Line>
      <Line label="Several of one kind become one" hint="With how many there are, such as messages of one program.">
        <Switch checked={group} onChange={({ target }) => set("group", target.checked)} />
      </Line>
    </div>
  );
}
