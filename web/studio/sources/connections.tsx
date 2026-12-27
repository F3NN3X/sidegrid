import { Fragment, type ReactNode, useRef, useState } from "react";
import type { WireConnection, WireConnectionKind, WireSignIn } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import type { Known } from "../pick/connection/known.ts";
import { RemoveQuestion } from "../pick/connection/remove-question.tsx";
import { howIs, TITLES, usePick } from "../pick/sensors/programs.ts";
import { Near } from "./near.tsx";
import { DOTS, WORDS } from "./needs.ts";
import part from "./part.module.css";
import { finds, Search } from "./search.tsx";

/** Rust Panel, which needs no key: only where it is, and that is in the settings. */
export const RUST_PANEL = "rust-panel";
const INFOPANEL = "infopanel";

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
}

/** What the one button of a connection is for. All of it is done in its form. */
function verbOf({ state, signIn }: WireConnection): string {
  if (state === "key") return "Enter again";
  return state === "out" && !signIn ? "Sign in" : "Change";
}

const kindOf = ({ kinds }: Known, id: string) => kinds.find((kind) => kind.for === id);

function Connection(props: {
  connection: WireConnection;
  kind?: WireConnectionKind;
  on: boolean;
  onOpen: () => void;
  onGone: (say: string) => void;
  /** What is set for all of its kind, under the last of them. */
  children?: ReactNode;
}) {
  const { connection, kind, onOpen, onGone } = props;
  const { title } = connection;
  const [asked, setAsked] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const words = connection.say ?? WORDS[connection.state];
  const what = kind?.title ?? connection.for;
  const verb = verbOf(connection);
  return (
    <Row
      state={DOTS[connection.state]}
      title={title}
      about={what === title ? words : `${what} · ${words}`}
      on={props.on}
      actions={
        kind ? (
          <Button aria-label={`${verb} ${title}`} onClick={onOpen}>
            {verb}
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
      {asked ? (
        <RemoveQuestion connection={connection} by={button} onKeep={() => setAsked(false)} onGone={onGone} />
      ) : (
        props.children
      )}
    </Row>
  );
}

function Said({ known, said }: Pick<Props, "known" | "said">) {
  return (
    <>
      {known.note && <Note kind="alert">{known.note}</Note>}
      {said && <Note kind="alert">{said}</Note>}
    </>
  );
}

/** It stands beside InfoPanel 2, the other program that the sensors can come from. */
function RustPanel({ known, on, onOpen }: { known: Known; on: boolean; onOpen: () => void }) {
  const pick = usePick(known.connections.find((one) => one.for === INFOPANEL));
  const { state, words } = howIs(RUST_PANEL, pick.known);
  const title = TITLES[RUST_PANEL];
  return (
    <Row
      state={state}
      title={title}
      about={words}
      on={on}
      actions={
        <Button aria-label={`Change ${title}`} onClick={onOpen}>
          Change
        </Button>
      }
    />
  );
}

/** What wants something of the user comes first. */
const rankOf = ({ state }: WireConnection) => (DOTS[state] === "none" || state === "ok" ? 1 : 0);

/** What Sidegrid is connected to, and what can be: accounts, apps and servers in one list. */
export function Connections({ known, said, open, onOpen, onGone }: Props) {
  const [typed, setTyped] = useState("");
  const isFound = finds(typed);
  const own = known.connections
    .filter((one) => isFound(one.title, kindOf(known, one.for)?.title))
    .sort((a, b) => rankOf(a) - rankOf(b));
  const lastCalendar = own.findLast((one) => one.for === "calendar");
  const free = known.kinds
    .filter((kind) => !kind.one || !known.connections.some((one) => one.for === kind.for))
    .filter((kind) => isFound(kind.title));
  const rustPanel = isFound(TITLES[RUST_PANEL]) && (
    <RustPanel
      key={RUST_PANEL}
      known={known}
      on={open?.for === RUST_PANEL}
      onOpen={() => onOpen({ for: RUST_PANEL })}
    />
  );
  const isBeside = [...own, ...free].some((one) => one.for === INFOPANEL);
  return (
    <Parts>
      <Said known={known} said={said} />
      <section>
        <h2>Connections</h2>
        <p className={part.lead}>
          Your accounts, apps and servers. A key or a password goes only to the address you enter it for, and is never
          shown again.
        </p>
        <Search label="Search what can be connected" placeholder="Search by name" value={typed} onValue={setTyped} />
        {own.length + free.length === 0 && !rustPanel && (
          <Empty icon="search" title="Nothing is called that">
            <p>A server or a service that isn't here can come with a plugin, in Marketplace.</p>
            <Button onClick={() => setTyped("")}>Show all</Button>
          </Empty>
        )}
        <Rows label="Connections">
          {own.map((connection) => (
            <Fragment key={connection.id}>
              {connection.for === INFOPANEL && rustPanel}
              <Connection
                connection={connection}
                kind={kindOf(known, connection.for)}
                on={open?.id === connection.id}
                onOpen={() => onOpen({ id: connection.id, for: connection.for })}
                onGone={onGone}
              >
                {connection === lastCalendar && <Near />}
              </Connection>
            </Fragment>
          ))}
          {!isBeside && rustPanel}
          {free.flatMap((kind) => [
            kind.for === INFOPANEL && rustPanel,
            <Row
              key={`new ${kind.for}`}
              state="none"
              title={kind.title}
              about={known.connections.some((one) => one.for === kind.for) ? "Another one" : "Not connected"}
              on={open !== undefined && !open.id && open.for === kind.for}
              actions={
                <Button aria-label={`Add ${kind.title}`} onClick={() => onOpen({ for: kind.for })}>
                  Add
                </Button>
              }
            />,
          ])}
        </Rows>
      </section>
    </Parts>
  );
}

/** What has decks, with those under it. */
export function DeckConnections({ known, said, open, onOpen, onGone, children }: Props & { children: ReactNode }) {
  return (
    <Parts>
      <Said known={known} said={said} />
      <Rows label="Stream Deck">
        {known.connections
          .filter((one) => kindOf(known, one.for)?.decks)
          .map((one) => (
            <Connection
              key={one.id}
              connection={one}
              kind={kindOf(known, one.for)}
              on={open?.id === one.id}
              onOpen={() => onOpen({ id: one.id, for: one.for })}
              onGone={onGone}
            />
          ))}
      </Rows>
      {children}
    </Parts>
  );
}
