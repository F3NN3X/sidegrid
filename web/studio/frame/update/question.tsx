import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { installUpdate, later, type Update } from "./state.ts";
import styles from "./update.module.css";
import { Written } from "./written.tsx";

/** What it does now, in words. */
function busyWith({ doing, percent }: Update): string {
  if (doing === "fetching") return typeof percent === "number" ? `Fetching it: ${percent} %` : "Fetching it…";
  if (doing === "saving") return "Making a backup of everything of yours…";
  if (doing === "leaving") return "Saving, and closing Sidegrid…";
  return "One moment…";
}

/** Asks before anything is installed: what is new, and what happens meanwhile. The app does the rest, and says how far it is. */
export function UpdateQuestion({ update, onClose }: { update: Update; onClose: () => void }) {
  const { found, doing, wrong, wanted } = update;
  if (!found) return null;
  const { version, ready } = found;
  const isGoing = doing === "saving" || doing === "leaving";
  const busy = wanted || isGoing ? busyWith(update) : undefined;
  const notNow = () => {
    if (isGoing) return;
    void later();
    onClose();
  };
  return (
    <Dialog
      title={`Version ${version} is here`}
      onClose={notNow}
      foot={
        <>
          <Button disabled={isGoing} onClick={notNow}>
            Later
          </Button>
          {wrong?.without && !busy && (
            <Button onClick={() => installUpdate(version, true)}>Install it without a backup</Button>
          )}
          <Button kind="main" disabled={busy !== undefined} onClick={() => installUpdate(version)}>
            {wrong ? "Try it again" : ready ? "Install it" : "Fetch and install it"}
          </Button>
        </>
      }
    >
      <div className={styles.question}>
        {/* First, so that it is seen in the smallest window too. */}
        {busy && (
          <p role="status" className={styles.busy}>
            {busy}
            {doing === "fetching" && <progress max={100} value={update.percent ?? undefined} />}
          </p>
        )}
        {wrong && !busy && (
          <Note kind="alert">
            <p>{wrong.say}</p>
            {wrong.without && <p>Without one, nothing brings your screens back if the new version spoils them.</p>}
          </Note>
        )}
        <section className={styles.scroll} aria-label="What is new">
          <Written text={found.news.trim() || "It doesn't say what is new."} />
        </section>
        <p>
          Sidegrid {wrong?.without ? "" : "makes a backup, "}closes its windows and comes back by itself. Your displays
          stand still for a moment and then go on.
        </p>
      </div>
    </Dialog>
  );
}
