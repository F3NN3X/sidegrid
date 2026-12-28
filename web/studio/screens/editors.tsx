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
      ? `Pair again. Its key no longer works since Sidegrid left port ${left}. Open Studio on port ${location.port}`
      : `${!isOn ? "Editing disabled" : connected ? "Connected" : "Disconnected"}, paired on ${letIn(since)}`;
  return (
    <section data-help="displays/edit-from-another-pc">
      <div className={styles.head}>
        <h2>Paired PCs with editing access</h2>
      </div>
      <p className={styles.remotes}>
        {isOn
          ? "Each paired PC can edit screens, widgets, themes and library items in a browser. It cannot access settings, passwords, programs, packages or alerts."
          : "Editing is disabled. Turn on Allow editing from other PCs in Settings › Network."}
      </p>
      <Rows label="Paired PCs with editing access">
        {editors.map((one) => (
          <Row
            key={one.id}
            title={one.title}
            state={one.connected ? "ok" : "none"}
            about={aboutOf(one)}
            actions={
              <Button aria-label={`Revoke access for ${one.title}`} onClick={() => onSendAway(one)}>
                Revoke access
              </Button>
            }
          />
        ))}
      </Rows>
    </section>
  );
}
