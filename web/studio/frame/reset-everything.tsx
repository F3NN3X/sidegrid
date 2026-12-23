import { useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Note } from "../../ui/note.tsx";
import styles from "./reset-everything.module.css";

/** Why it isn't done. `halfway`: it can have been, or goes on later, so nobody can say that nothing was. */
export interface NotDone {
  say: string;
  left: string[];
  halfway?: boolean;
}

interface Props {
  /** Does it. When something isn't in the backup it says what, and only goes on with `accept`. */
  reset: (accept: boolean) => Promise<NotDone | undefined>;
  onDone?: () => void;
}

/** The button that begins anew, and what is asked before it does. It says what goes and what stays (store/rescue.rs). */
export function ResetEverything({ reset, onDone }: Props) {
  const [isAsked, setAsked] = useState(false);
  const [isBusy, setBusy] = useState(false);
  const [no, setNo] = useState<NotDone>();
  const left = no?.left ?? [];
  const close = () => {
    if (isBusy) return;
    setAsked(false);
    setNo(undefined);
  };
  const go = async () => {
    setBusy(true);
    const why = await reset(left.length > 0);
    setBusy(false);
    setNo(why);
    if (why) return;
    setAsked(false);
    onDone?.();
  };
  return (
    <>
      <Button kind="bad" onClick={() => setAsked(true)}>
        Reset everything…
      </Button>
      {isAsked && (
        <Dialog
          help="files-and-backups/reset-everything"
          title="Reset everything?"
          onClose={close}
          foot={
            no?.halfway ? (
              <Button onClick={close}>Close</Button>
            ) : (
              <>
                <Button disabled={isBusy} onClick={close}>
                  Keep everything
                </Button>
                <Button kind="bad" disabled={isBusy} onClick={go}>
                  {isBusy ? "Making a backup…" : left.length > 0 ? "Reset all the same" : "Reset everything"}
                </Button>
              </>
            )
          }
        >
          {no?.halfway ? (
            <Note kind="alert">
              <p>{no.say}</p>
            </Note>
          ) : left.length > 0 ? (
            <Note kind="alert">
              <p>
                Nothing is reset yet. A backup can't have these. They would go too, and lie in state/set-aside for 30
                days:
              </p>
              <ul className={styles.left}>
                {left.slice(0, 20).map((name) => (
                  <li key={name}>
                    <code>{name}</code>
                  </li>
                ))}
              </ul>
              {left.length > 20 && <p>And {left.length - 20} more.</p>}
            </Note>
          ) : (
            <>
              <p>Sidegrid makes a backup first. If that can't be made, nothing is changed.</p>
              <div className={styles.both}>
                <section>
                  <h3>What goes</h3>
                  <ul>
                    <li>Your screens, widgets, themes, and what is in the library</li>
                    <li>The settings, rules and alerts</li>
                    <li>Your displays, and other PCs that may edit: each is let in again by its code</li>
                    <li>Your connections</li>
                  </ul>
                </section>
                <section>
                  <h3>What stays</h3>
                  <ul>
                    <li>Installed packages</li>
                    <li>The keys of your connections, for when you put the backup back</li>
                    <li>Your sign-in to Themely. Sign out in the Marketplace</li>
                    <li>Remotes, and what coding agents tell Sidegrid</li>
                    <li>Earlier values, backups and the log</li>
                  </ul>
                </section>
              </div>
              {no && (
                <Note kind="alert">
                  <p>Nothing was reset. {no.say}</p>
                </Note>
              )}
            </>
          )}
        </Dialog>
      )}
    </>
  );
}
