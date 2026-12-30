// What a backup brings back, what it replaces and what isn't in it: seen before anything is done.

import { useState } from "react";
import type { WireBackupCounts, WireBackupFile } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { useWhen } from "../../draw/when.ts";
import { say } from "../../frame/messages.tsx";
import { NOT_SAVED, restore, useBackups } from "./list.ts";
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
  const go = async (without = false) => {
    setWhy(undefined);
    const wrong = await restore(backup, without);
    if (wrong) return setWhy(wrong);
    say("Backup restored. Your previous data is saved in the backup list.");
    onClose();
  };
  // What is in neither is no news.
  const parts = PARTS.filter(({ key }) => (inside[key] ?? 0) > 0 || !now || (now[key] ?? 0) > 0);
  return (
    <Dialog
      help="files-and-backups/put-one-back"
      title="Restore this backup?"
      onClose={() => isBusy || onClose()}
      foot={
        <>
          <Button disabled={isBusy} onClick={onClose}>
            Cancel
          </Button>
          <Button kind="main" disabled={doing !== undefined} onClick={() => go()}>
            {isBusy ? "One moment" : "Restore"}
          </Button>
        </>
      }
    >
      <p>
        {when(backup.made) ?? backup.made}. {WHY[backup.why]}
        {backup.program && `, with Sidegrid ${backup.program}`}.
      </p>
      <p>
        <b>Restoring replaces all current items in these categories</b>, including items missing from this backup.
        Sidegrid backs up your current data first.
      </p>
      {backup.why !== "file" && inside.others && !now?.others && (
        <Note kind="alert">
          <p>
            This backup turns on <b>Let other devices connect</b>. Devices on your network or VPN can then reach
            Sidegrid, but still need to be paired. You can turn it off again in Settings, under Network.
          </p>
        </Note>
      )}
      <table className={styles.counts}>
        <thead>
          <tr>
            <td />
            <th scope="col">Restored</th>
            <th scope="col">Replaced</th>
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
            <th scope="row">Settings, except Safety and the backup schedule</th>
            <td>{inside.settings ? "From backup" : "Defaults"}</td>
            <td>{now && !now.settings ? "Defaults" : "Current settings"}</td>
          </tr>
        </tbody>
      </table>
      <p>
        This includes library tags, custom value names and limits, alert appearance and quiet hours. Files Sidegrid does
        not recognise in <code>mine</code> move to <code>state/set-aside</code> for 30 days before deletion.
      </p>
      <NotInIt backup={backup} />
      {why && (
        // It can be below what is seen of a long one.
        <div ref={(own) => void own?.scrollIntoView({ block: "nearest" })}>
          {why === NOT_SAVED ? (
            <Note kind="alert">
              <p>
                {NOT_SAVED} Nothing was restored. Try again in a moment, or restore without them: the backup of your
                current data won't have those changes, and changes to settings and displays are lost.
              </p>
              <Button disabled={doing !== undefined} onClick={() => go(true)}>
                Restore without them
              </Button>
            </Note>
          ) : (
            <Note kind="alert">{why}</Note>
          )}
        </div>
      )}
    </Dialog>
  );
}

function NotInIt({ backup: { why, packages, left, more } }: { backup: WireBackupFile }) {
  const missing = packages.filter(({ here }) => !here).map(({ title }) => title);
  return (
    <section className={styles.not} aria-label="Excluded from restore">
      <h3>Excluded from restore</h3>
      <ul>
        <li>
          Connections keep credentials saved on this PC only if the address matches. Re-enter other passwords and keys.
        </li>
        <li>
          Displays stay paired if they are paired now and are also in this backup. Displays that aren't in it are
          removed: pair them again with a code.
        </li>
        <li>Safety settings and the backup schedule stay unchanged.</li>
        {why !== "file" && <li>If this backup doesn't allow editing from other PCs, that is turned off.</li>}
        {why === "file" && (
          <>
            <li>Imported backups keep this PC's network, startup, update and notification permissions unchanged.</li>
            <li>
              Existing displays keep permission settings for Stream Deck keys and agent responses. New displays start
              with both permissions off.
            </li>
            <li>Certificates trusted on another PC need approval again.</li>
          </>
        )}
        <li>
          Installed packages on this PC stay installed.
          {missing.length > 0 && (
            <>
              {" "}
              Reinstall these missing packages in Marketplace: <b>{missing.join(", ")}</b>.
            </>
          )}
        </li>
        <li>Value history stays unchanged.</li>
        {left.length > 0 && (
          <li>
            Files excluded from backup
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
