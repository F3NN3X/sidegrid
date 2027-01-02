import type { WireRemotes } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Field } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { Switch } from "../../ui/switch.tsx";
import { READS, REMOTES_MAY } from "../pick/display/let-in.tsx";
import styles from "./cards.module.css";

type Remote = WireRemotes["remotes"][number];

interface Props {
  remotes: readonly Remote[];
  letIn: (since: string) => string;
  /** Lets one in. Left out: that is done on the PC that runs Sidegrid. */
  onPair?: () => void;
  onRead: (remote: Remote, reads: boolean) => void;
  onSendAway: (remote: Remote) => void;
}

/** What changes the displays from elsewhere, such as a Stream Deck. What they may do is told before one is let in, and can be read here. */
export function Remotes({ remotes, letIn, onPair, onRead, onSendAway }: Props) {
  const aboutOf = ({ left, connected, since }: Remote) =>
    left === undefined
      ? `${connected ? "Connected" : "Disconnected"}, paired on ${letIn(since)}`
      : `Pair again. Replace port ${left} with ${location.port} in the remote's address. Enter its code using the same name.`;
  return (
    <section data-help="remotes">
      <div className={styles.head}>
        <h2>Remotes</h2>
        {onPair && (
          <Button icon="pointer" onClick={onPair}>
            Connect a Stream Deck or another remote
          </Button>
        )}
      </div>
      {remotes.length > 0 && (
        <Rows label="Remotes">
          {remotes.map((remote) => (
            <Row
              key={remote.id}
              title={remote.title}
              state={remote.connected ? "ok" : "none"}
              about={aboutOf(remote)}
              actions={
                <Button aria-label={`Unpair ${remote.title}`} onClick={() => onSendAway(remote)}>
                  Unpair
                </Button>
              }
            >
              {remote.left === undefined && (
                <Field {...READS} across>
                  <Switch checked={remote.reads} onChange={({ target }) => onRead(remote, target.checked)} />
                </Field>
              )}
            </Row>
          ))}
        </Rows>
      )}
      <details className={styles.may}>
        <summary>
          <Icon name="right" />
          What remotes can do
        </summary>
        <p>{REMOTES_MAY} Reading values requires separate permission.</p>
      </details>
    </section>
  );
}
