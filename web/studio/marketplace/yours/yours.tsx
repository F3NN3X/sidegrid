import { useCallback, useEffect, useState } from "react";
import type { WireSentAll } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Empty, Note } from "../../../ui/note.tsx";
import { Row, Rows } from "../../../ui/rows.tsx";
import { useWhen } from "../../draw/when.ts";
import { SignInToSend } from "../../frame/export/send/sign-in.tsx";
import { Pages, Stands } from "../../frame/export/send/stands.tsx";
import { useSender } from "../../frame/export/send/use-sender.ts";
import { Waiting } from "../../frame/waiting.tsx";
import { ask } from "../../server.ts";
import styles from "./yours.module.css";

/** What the user sent to Themely from this PC, and how it stands. Themely is asked each time this is opened, when they are signed in to send. */
export function Yours() {
  const when = useWhen();
  const sender = useSender();
  const { isReady } = sender;
  const [told, setTold] = useState<WireSentAll>();
  const [isAsking, setAsking] = useState(false);
  const [isSigning, setSigning] = useState(false);
  const look = useCallback(async (isNow: boolean) => {
    setAsking(true);
    try {
      const answer = await ask(`/api/sent${isNow ? "?now=true" : ""}`);
      if (answer.ok) setTold((await answer.json()) as WireSentAll);
      else setTold({ sent: [], say: "What you sent can't be read now. Try again." });
    } catch {
      setTold((before) => ({ sent: before?.sent ?? [], say: "Server not responding. Try again." }));
    }
    setAsking(false);
  }, []);
  useEffect(() => void look(isReady), [isReady, look]);
  if (!told) return <Waiting />;
  const { sent, say } = told;
  return (
    <section className={styles.yours} data-help="own-packages/publish-on-themely">
      <div className={styles.head}>
        <h2>Yours</h2>
        {sent.length > 0 && (
          <Button disabled={isAsking} onClick={() => (isReady ? void look(true) : setSigning(true))}>
            {isReady ? (isAsking ? "Connecting to Themely…" : "Check again") : "Sign in to see how they stand"}
          </Button>
        )}
        {isReady && <Button onClick={() => void sender.signOut()}>Sign out</Button>}
      </div>
      {say && (
        <Note kind="alert">
          <p>{say}</p>
        </Note>
      )}
      {sent.length === 0 && !say && (
        <Empty icon="upload" title="Nothing sent yet">
          <p>
            Open a widget or a theme of your own and select File › Send to Themely. A data source is sent from
            Installed, once you have installed it from its folder.
          </p>
        </Empty>
      )}
      {sent.length > 0 && (
        <Rows label="Sent to Themely">
          {sent.map((own) => (
            <Row
              key={own.id}
              title={own.title}
              about={`${own.id} ${own.version}, sent on ${when(own.at)}`}
              actions={<Pages sent={own} />}
            >
              <Stands sent={own} />
            </Row>
          ))}
        </Rows>
      )}
      {isSigning && !isReady && <SignInToSend sender={sender} onClose={() => setSigning(false)} />}
    </section>
  );
}
