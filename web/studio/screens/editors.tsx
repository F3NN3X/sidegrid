import type { WireRemotes } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import styles from "./cards.module.css";

interface Props {
  editors: WireRemotes["remotes"];
  /** Whether they may now. */
  isOn: boolean;
  letIn: (since: string) => string;
  onSendAway: (one: WireRemotes["remotes"][number]) => void;
}

/** The other PCs that were let in to edit. */
export function Editors({ editors, isOn, letIn, onSendAway }: Props) {
  const aboutOf = ({ left, connected, since }: (typeof editors)[number]) =>
    left !== undefined
      ? `Has to be let in again: Sidegrid left port ${left}, where its key was good. Open the studio there at port ${location.port}`
      : `${!isOn ? "Can’t edit now" : connected ? "Connected" : "Not connected"}, let in on ${letIn(since)}`;
  return (
    <section data-help="displays/edit-from-another-pc">
      <div className={styles.head}>
        <h2>PCs that may edit</h2>
      </div>
      <p className={styles.remotes}>
        {isOn
          ? "Each has the studio in its browser, and can change your screens, widgets, themes and library. Your settings, passwords, programs, packages and alerts are not told to it."
          : "Settings has this switched off, under Network: none of them can edit until Other PCs may edit is on again."}
      </p>
      <Rows label="PCs that may edit">
        {editors.map((one) => (
          <Row
            key={one.id}
            title={one.title}
            state={one.connected ? "ok" : "none"}
            about={aboutOf(one)}
            actions={
              <Button aria-label={`Send away ${one.title}`} onClick={() => onSendAway(one)}>
                Send away
              </Button>
            }
          />
        ))}
      </Rows>
    </section>
  );
}
