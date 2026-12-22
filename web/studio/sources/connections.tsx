import { useRef, useState } from "react";
import type { WireConnection, WireConnectionKind, WireSignIn } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import type { State } from "../../ui/dot.tsx";
import { Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { Decks } from "./decks.tsx";
import styles from "./part.module.css";
import { RemoveQuestion } from "./remove-question.tsx";
import type { Known } from "./section.tsx";

const WORDS: Record<WireConnection["state"], string> = {
  ok: "Connected",
  waiting: "Waiting",
  off: "Off",
  key: "Enter the key again.",
  out: "Sign in.",
  wrong: "Doesn't work",
};
const DOTS: Record<WireConnection["state"], State> = {
  ok: "ok",
  waiting: "none",
  off: "none",
  key: "warn",
  out: "warn",
  wrong: "bad",
};

/** The form that is open. */
export interface Open {
  /** None: it is a new one. */
  id?: string;
  for: string;
  /** What came of signing in, and how often that was started from here. */
  toDo?: WireSignIn;
  said?: string;
  begun?: number;
}

interface Props {
  known: Known;
  /** What is left to do for one that is gone. */
  said: string;
  open?: Open;
  onOpen: (open: Open) => void;
  onGone: (say: string) => void;
  onChange: () => Promise<void>;
}

function Connection(props: {
  connection: WireConnection;
  kind?: WireConnectionKind;
  on: boolean;
  onOpen: () => void;
  onGone: (say: string) => void;
}) {
  const { connection, kind, onOpen, onGone } = props;
  const { title } = connection;
  const [asked, setAsked] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const words = connection.say ?? WORDS[connection.state];
  const what = kind?.title ?? connection.for;
  return (
    <Row
      state={DOTS[connection.state]}
      title={title}
      about={what === title ? words : `${what} · ${words}`}
      on={props.on}
      actions={
        kind ? (
          <Button aria-label={`Change ${title}`} onClick={onOpen}>
            Change
          </Button>
        ) : (
          // Without its form it can only go.
          !asked && (
            <Button ref={button} aria-label={`Remove ${title}`} onClick={() => setAsked(true)}>
              Remove
            </Button>
          )
        )
      }
    >
      {asked && <RemoveQuestion connection={connection} by={button} onKeep={() => setAsked(false)} onGone={onGone} />}
    </Row>
  );
}

/** What Sidegrid is connected to, and what can be: accounts, apps and places in one list. */
export function Connections({ known, said, open, onOpen, onGone, onChange }: Props) {
  const kindOf = (id: string) => known.kinds.find((kind) => kind.for === id);
  const free = known.kinds.filter((kind) => !kind.one || !known.connections.some((c) => c.for === kind.for));
  return (
    <Parts>
      {known.note && <Note kind="alert">{known.note}</Note>}
      {said && <Note kind="alert">{said}</Note>}
      {known.connections.length > 0 && (
        <section>
          <h2>Connections</h2>
          <Rows label="Connections">
            {known.connections.map((connection) => (
              <Connection
                key={connection.id}
                connection={connection}
                kind={kindOf(connection.for)}
                on={open?.id === connection.id}
                onOpen={() => onOpen({ id: connection.id, for: connection.for })}
                onGone={onGone}
              />
            ))}
          </Rows>
        </section>
      )}
      {known.connections
        .filter((connection) => kindOf(connection.for)?.decks)
        .map((connection) => (
          <Decks key={connection.id} connection={connection} onChange={onChange} />
        ))}
      {free.length > 0 && (
        <section>
          <h2>Can be connected</h2>
          <p className={styles.lead}>A key or a password goes only to the address you enter it for.</p>
          <Rows label="Can be connected" small>
            {free.map((kind) => (
              <Row
                key={kind.for}
                title={kind.title}
                on={open !== undefined && !open.id && open.for === kind.for}
                actions={
                  <Button aria-label={`Add ${kind.title}`} onClick={() => onOpen({ for: kind.for })}>
                    Add
                  </Button>
                }
              />
            ))}
          </Rows>
        </section>
      )}
    </Parts>
  );
}
