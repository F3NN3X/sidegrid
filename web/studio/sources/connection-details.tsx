import { type Dispatch, type SetStateAction, useRef, useState } from "react";
import type { WireConnection, WireConnectionKind, WireSignIn, WireValueList } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { go, replace } from "../frame/address.ts";
import { ConnectionForm } from "../pick/connection/form.tsx";
import type { Known } from "../pick/connection/known.ts";
import { RemoveQuestion } from "../pick/connection/remove-question.tsx";
import { sourceOf } from "./cards.ts";
import { Near } from "./near.tsx";
import styles from "./section.module.css";
import { ToValues } from "./to-values.tsx";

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

/** What it belongs to is gone, and its form with that. */
function Orphan(props: { connection: WireConnection; onClose: () => void; onGone: (say: string) => void }) {
  const { connection, onClose, onGone } = props;
  const [asked, setAsked] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  return (
    <Details title={connection.title} about={connection.for} onClose={onClose}>
      <Group>
        <p>{connection.say}</p>
        {asked ? (
          <RemoveQuestion connection={connection} by={button} onKeep={() => setAsked(false)} onGone={onGone} />
        ) : (
          <Buttons>
            <Button ref={button} kind="bad" onClick={() => setAsked(true)}>
              Remove
            </Button>
          </Buttons>
        )}
      </Group>
    </Details>
  );
}

/** What can be done beside its form: its values, its decks, another one like it, and what is set for all of its kind. */
function Beside(props: {
  saved: WireConnection;
  kind: WireConnectionKind;
  known: Known;
  list: WireValueList;
  onAnother: () => void;
}) {
  const { saved, kind, known, list, onAnother } = props;
  const source = sourceOf(saved, known, list.sources);
  const count = list.values.filter((one) => one.source === source?.id).length;
  const isEmpty = count === 0 && kind.one && !kind.decks;
  return (
    <div className={styles.beside}>
      {!isEmpty && (
        <Group>
          <Buttons>
            {source && <ToValues of={source.id} count={count} />}
            {kind.decks && <Button onClick={() => go("sources", "decks")}>View decks</Button>}
            {!kind.one && (
              <Button icon="plus" aria-label={`Add another ${kind.title}`} onClick={onAnother}>
                Add another
              </Button>
            )}
          </Buttons>
        </Group>
      )}
      {kind.for === "calendar" && (
        <Group title="All your calendars" help="values/when-an-appointment-is-near">
          <Near />
        </Group>
      )}
    </div>
  );
}

interface Props {
  open: Open;
  known: Known;
  /** Undefined until it is there, and where nothing leads on from here. */
  list?: WireValueList;
  onOpen: Dispatch<SetStateAction<Open | undefined>>;
  /** Another one instead, once what is typed can go. */
  onOther: (open: Open) => void;
  /** It is gone or another one. `say`: what is left to do at the service. */
  onGone: (say: string) => Promise<void>;
  look: () => Promise<void>;
}

/** One connection, or one that is to be. */
export function ConnectionDetails({ open, known, list, onOpen, onOther, onGone, look }: Props) {
  const kind = known.kinds.find((one) => one.for === open.for);
  const saved = known.connections.find((one) => one.id === open.id);
  const gone = (say: string) => {
    // By now another one can be open.
    onOpen((now) => (now?.id === open.id ? undefined : now));
    void onGone(say);
  };
  if (!kind) return saved && <Orphan connection={saved} onClose={() => onOpen(undefined)} onGone={gone} />;
  return (
    <>
      <ConnectionForm
        // Another form when signing in begins: all that was typed is saved by then. When it ends it stays, with what was typed since.
        key={`${open.id ?? "new"} ${kind.for} ${open.begun}`}
        kind={kind}
        saved={saved}
        onDone={() => {
          onOpen(undefined);
          void look();
        }}
        onSaved={(say) => {
          onOpen(undefined);
          void onGone(say);
          // What a new one is for comes next.
          if (kind.decks && !open.id) replace("sources", "decks");
        }}
        onChange={look}
        onGone={gone}
        onSignIn={async ({ id, toDo, said }, isOpen) => {
          // First what is saved now: the form begins with that.
          await look();
          // By now another one can be open, or this one again.
          if (isOpen()) onOpen((now) => now && { id, for: now.for, toDo, said, begun: (now.begun ?? 0) + 1 });
        }}
        toDo={open.toDo}
        wasSaid={open.said}
      />
      {saved && list && (
        <Beside saved={saved} kind={kind} known={known} list={list} onAnother={() => onOther({ for: kind.for })} />
      )}
    </>
  );
}
