import type { Alert, Alerts, WireAlertsNow } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { MenuButton } from "../../../ui/menu.tsx";
import { Switch } from "../../../ui/switch.tsx";
import type { Doc } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { go } from "../../frame/address.ts";
import { useTell } from "../../pick/condition/condition.tsx";
import { inWords } from "../../pick/condition/sentence.ts";
import styles from "./alerts.module.css";
import { isFor, onAlert } from "./changes.ts";
import { mute, saySeen } from "./now.ts";
import { useWords } from "./said.ts";
import { colorOf, type Word } from "./word.ts";

interface Props {
  doc: Alerts;
  file: Doc<Alerts>;
  now: WireAlertsNow | undefined;
  wordOf: (alert: Alert) => Word | undefined;
  timeOf: (at: number) => string;
  /** Why something couldn't be done. */
  onFail: (why: string | undefined) => void;
}

/** What is wrong now. Nothing is said while nothing is. */
export function Open({ now, timeOf, onFail }: Pick<Props, "now" | "timeOf" | "onFail">) {
  const words = useWords();
  if (!now?.open.length) return null;
  return (
    <section className={styles.open} aria-label="Wrong now">
      <h3>Wrong now</h3>
      <ul>
        {now.open.map(({ id, title, severity, text, since, test }) => {
          const said = words(text);
          return (
            <li key={id}>
              <Dot state={colorOf(severity)} />
              <span>
                <b>{title}</b>
                {said !== title && <span>{said}</span>}
                <small>{`${test ? "Only shown to try it, at" : "Since"} ${timeOf(since)}`}</small>
              </span>
              <Button aria-label={`Seen: ${title}`} onClick={async () => onFail(await saySeen(id))}>
                Seen
              </Button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** All alerts off, or quiet for a while. */
export function AllSwitch({ doc, file, now, timeOf, onFail }: Omit<Props, "wordOf">) {
  const { muted } = now ?? {};
  // Without an end it is a time that nobody lives to see.
  const isForever = muted !== undefined && muted > Date.now() + 366 * 24 * 3600_000;
  const quiet = async (how: number | boolean) => onFail(await mute(how));
  return (
    <div className={styles.switches}>
      {muted === undefined ? (
        <MenuButton
          label="Mute all alerts"
          items={[
            { id: "hour", title: "For an hour", onChoose: () => quiet(60) },
            { id: "day", title: "For a day", onChoose: () => quiet(24 * 60) },
            { id: "always", title: "Until I end it", onChoose: () => quiet(true) },
          ]}
        >
          Mute
        </MenuButton>
      ) : (
        <>
          <span role="status">{isForever ? "Muted until you end it" : `Muted until ${timeOf(muted)}`}</span>
          <Button onClick={() => quiet(false)}>End it</Button>
        </>
      )}
      <Switch
        aria-label="Use alerts"
        data-tip={doc.off ? "All alerts are off" : "Switch all alerts off"}
        checked={!doc.off}
        onChange={({ target }) => file.change((all) => put(all, "off", target.checked ? undefined : true))}
      />
    </div>
  );
}

/** What an alert waits for, as a sentence. */
export function useSentence(): (alert: Omit<Alert, "id">) => string {
  const tell = useTell();
  return ({ when, notice, for: held, until }) => {
    if (notice) {
      const { apps = [], has } = notice;
      const of = apps.filter((name) => isFor(notice, name)).join(" or ") || "any program you allow";
      return `A notification of ${of}${has ? ` that says “${has}”` : ""}`;
    }
    if (when === undefined) return "Nothing yet";
    const [begins, ends] = [inWords(when, tell), until === undefined ? "" : `, until ${inWords(until, tell)}`];
    return `${begins}${held ? ` for ${held} s` : ""}${ends}`;
  };
}

/** Each alert with how it stands. A press on it opens it. */
export function List({ doc, file, wordOf }: Pick<Props, "doc" | "file" | "wordOf">) {
  const sentence = useSentence();
  return (
    <ul className={styles.list} aria-label="Alerts">
      {doc.alerts.map((alert) => {
        const { id, title, off } = alert;
        const word = wordOf(alert);
        return (
          <li key={id} data-alert={id} data-idle={off || doc.off ? "" : undefined}>
            <button type="button" onClick={() => go("rules", "alerts", id)}>
              <b>{title}</b>
              <span>{sentence(alert)}</span>
              <small>
                <Dot state={word?.color ?? "none"} />
                <span>{word?.words ?? "Asking the server"}</span>
              </small>
            </button>
            <Switch
              aria-label={`Use ${title}`}
              checked={!off}
              onChange={({ target }) =>
                file.change(onAlert(id, (now) => put(now, "off", target.checked ? undefined : true)))
              }
            />
          </li>
        );
      })}
    </ul>
  );
}
