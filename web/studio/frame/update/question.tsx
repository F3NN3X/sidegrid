import { useEffect, useState } from "react";
import type { WireBeforeQuit } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { ask } from "../../server.ts";
import { installUpdate, later, type Update } from "./state.ts";
import styles from "./update.module.css";
import { Written } from "./written.tsx";

/** What it does now, in words. */
function busyWith({ doing, percent }: Update): string {
  if (doing === "fetching") return typeof percent === "number" ? `Downloading ${percent}%` : "Downloading…";
  if (doing === "saving") return "Creating a backup…";
  if (doing === "leaving") return "Saving and closing Sidegrid…";
  return "One moment…";
}

/** What changes outside Sidegrid when it closes for this, such as a call that is unmuted then. It can become so while this is open. */
function useBeforeQuit(): string | undefined {
  const [say, setSay] = useState<string>();
  useEffect(() => {
    let isOpen = true;
    const look = async () => {
      const answer = await ask("/api/before-quit");
      const said = answer.ok ? ((await answer.json()) as WireBeforeQuit).say : undefined;
      if (isOpen) setSay(said);
    };
    const again = () => void look().catch(() => {});
    again();
    const every = setInterval(again, 3000);
    return () => {
      isOpen = false;
      clearInterval(every);
    };
  }, []);
  return say;
}

/** Asks before anything is installed: what is new, and what happens meanwhile. The app does the rest, and says how far it is. */
export function UpdateQuestion({ update, onClose }: { update: Update; onClose: () => void }) {
  const { found, doing, wrong, wanted } = update;
  const before = useBeforeQuit();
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
      title={`Version ${version} is available`}
      onClose={notNow}
      foot={
        <>
          <Button disabled={isGoing} onClick={notNow}>
            Later
          </Button>
          {wrong?.without && !busy && (
            <Button onClick={() => installUpdate(version, true)}>Install without backup</Button>
          )}
          <Button kind="main" disabled={busy !== undefined} onClick={() => installUpdate(version)}>
            {wrong ? "Retry" : ready ? "Install now" : "Download and install"}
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
            {wrong.without && (
              <p>Without a new backup, you may not get your screens back if the new version damages them.</p>
            )}
          </Note>
        )}
        {before && <Note kind="alert">{before}</Note>}
        <section className={styles.scroll} aria-label="What's new">
          <Written text={found.news.trim() || "No release notes available."} />
        </section>
        <p>
          Sidegrid {wrong?.without ? "" : "creates a backup, then "}closes and restarts automatically. Displays pause
          briefly.
        </p>
      </div>
    </Dialog>
  );
}
