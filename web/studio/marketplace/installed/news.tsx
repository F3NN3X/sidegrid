import type { WireMarketUpdates } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Field } from "../../../ui/field.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { useWhen } from "../../draw/when.ts";
import { orNone, put } from "../../files/fields.ts";
import { useFile } from "../../files/use.ts";
import { lookNow } from "../../frame/package-updates.ts";
import styles from "./news.module.css";

/** How all of them stand together. What is wrong with one is said at that one. */
function sentence({ looking, current, waits, stopped, say, asked, packages }: WireMarketUpdates): string {
  if (looking) return "Looking for newer versions…";
  if (say) return say;
  const theirs = packages.filter(({ state }) => state !== "own");
  if (theirs.length === 0 && packages.length > 0) return "None of these is from Themely, so nothing newer comes.";
  if (current)
    return theirs.length < packages.length ? "Everything from Themely is up to date." : "Everything is up to date.";
  if (waits > 0) return waits === 1 ? "One waits for you." : `${waits} wait for you.`;
  if (asked === undefined) return "Themely wasn't asked yet.";
  // That is said already.
  return stopped > 0 ? "" : "Not everything is up to date.";
}

/** Whether there are newer versions, and whether they go in by themselves. */
export function News({ told }: { told: WireMarketUpdates }) {
  const { doc, file } = useFile("settings");
  const { looking, stopped, asked, done } = told;
  const how = sentence(told);
  const when = useWhen();
  return (
    <section className={styles.news} aria-label="Newer versions" data-help="packages/a-newer-one">
      <div className={styles.now}>
        <div className={styles.how} role="status">
          {stopped > 0 && (
            <p>
              <strong>{`Themely stopped ${stopped === 1 ? "one" : stopped} of these.`}</strong>
            </p>
          )}
          {how && <p>{how}</p>}
          {asked !== undefined && <small>{`Themely was last heard on ${when(asked)}.`}</small>}
        </div>
        <Button disabled={looking} onClick={() => void lookNow()}>
          Look now
        </Button>
        {doc && (
          <Field label="Update by themselves" across>
            <Switch
              checked={doc.updates?.packages !== false}
              onChange={({ target }) =>
                file.change((doc) =>
                  put(doc, "updates", orNone(put(doc.updates ?? {}, "packages", target.checked ? undefined : false))),
                )
              }
            />
          </Field>
        )}
      </div>
      {done.length > 0 && (
        <details>
          <summary>What was updated</summary>
          <ul>
            {done.map(({ id, title, before, version, at }) => (
              <li key={`${id} ${at}`}>
                {`${title}, from ${before} to ${version}`} <small>{when(at)}</small>
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}
