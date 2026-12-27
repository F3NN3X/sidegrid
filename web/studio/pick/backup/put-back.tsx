// What a backup brings back, what it replaces and what isn't in it: seen before anything is done.

import { useState } from "react";
import type { WireBackupCounts, WireBackupFile } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { useWhen } from "../../draw/when.ts";
import { say } from "../../frame/messages.tsx";
import { restore, useBackups } from "./list.ts";
import styles from "./put-back.module.css";
import { PARTS, WHY } from "./words.ts";

interface Props {
  backup: WireBackupFile;
  inside: WireBackupCounts;
  now?: WireBackupCounts;
  onClose: () => void;
}

export function PutBack({ backup, inside, now, onClose }: Props) {
  const { doing } = useBackups();
  const when = useWhen();
  const [why, setWhy] = useState<string>();
  const isBusy = doing === "restore";
  const go = async () => {
    setWhy(undefined);
    const wrong = await restore(backup);
    if (wrong) return setWhy(wrong);
    say("The backup is back. How it was before is a backup too, in the list.");
    onClose();
  };
  // What is in neither is no news.
  const parts = PARTS.filter(({ key }) => inside[key] > 0 || !now || now[key] > 0);
  return (
    <Dialog
      help="files-and-backups/put-one-back"
      title="Put this backup back?"
      onClose={() => isBusy || onClose()}
      foot={
        <>
          <Button disabled={isBusy} onClick={onClose}>
            Cancel
          </Button>
          <Button kind="main" disabled={doing !== undefined} onClick={go}>
            {isBusy ? "One moment" : "Put it back"}
          </Button>
        </>
      }
    >
      <p>
        {when(backup.made) ?? backup.made}. {WHY[backup.why]}
        {backup.program && `, with Sidegrid ${backup.program}`}.
      </p>
      <p>
        <b>All you have of these now is replaced</b>, also what isn't in the backup. Before that, Sidegrid makes a
        backup of how it is now, so you can go back.
      </p>
      <table className={styles.counts}>
        <thead>
          <tr>
            <td />
            <th scope="col">Comes back</th>
            <th scope="col">Is replaced</th>
          </tr>
        </thead>
        <tbody>
          {parts.map(({ key, title }) => (
            <tr key={key}>
              <th scope="row">{title}</th>
              <td>{inside[key]}</td>
              <td>{now ? now[key] : "?"}</td>
            </tr>
          ))}
          <tr>
            <th scope="row">Settings, except Safety</th>
            <td>{inside.settings ? "As they were" : "The usual ones"}</td>
            <td>{now && !now.settings ? "The usual ones" : "As they are"}</td>
          </tr>
        </tbody>
      </table>
      <p>
        With the library go its tags, with the connections the names and limits you gave to values, and with the alerts
        their quiet hours and look. Files in the data folder that Sidegrid doesn't know are in no backup: those in{" "}
        <code>mine</code> are moved to <code>state/set-aside</code>, and deleted after 30 days.
      </p>
      <NotInIt backup={backup} />
      {why && (
        // It can be below what is seen of a long one.
        <div ref={(own) => void own?.scrollIntoView({ block: "nearest" })}>
          <Note kind="alert">{why}</Note>
        </div>
      )}
    </Dialog>
  );
}

function NotInIt({ backup: { why, packages, left, more } }: { backup: WireBackupFile }) {
  const missing = packages.filter(({ here }) => !here).map(({ title }) => title);
  return (
    <section className={styles.not} aria-label="What isn't in it">
      <h3>What isn't in it</h3>
      <ul>
        <li>
          Passwords and keys. A connection that has one on this PC keeps it, if it goes to the same place. Any other one
          asks for it.
        </li>
        <li>The way in for your displays. Those that are let in now stay so, and any other one needs a code again.</li>
        <li>What is allowed on this PC. Safety stays as it is here, and another PC may edit only if it may now.</li>
        {why === "file" && (
          <>
            <li>
              Who gets in, and what starts by itself. Network, Start, updates and the programs whose notifications are
              read stay as they are here.
            </li>
            <li>
              What a display may do. Whether it may press Stream Deck keys or answer an agent stays as it is here, and
              is off for a display that is new here.
            </li>
            <li>Certificates you accepted on another PC. You are asked again.</li>
          </>
        )}
        <li>
          Installed packages. Those on this PC stay.
          {missing.length > 0 && (
            <>
              {" "}
              Not here, and to be installed again in Marketplace: <b>{missing.join(", ")}</b>.
            </>
          )}
        </li>
        <li>The history of values. It stays as it is.</li>
        {left.length > 0 && (
          <li>
            Files that couldn't be packed:
            <ul>
              {left.map((name) => (
                <li key={name}>
                  <code>{name}</code>
                </li>
              ))}
              {more && <li>and {more} more</li>}
            </ul>
          </li>
        )}
      </ul>
    </section>
  );
}
