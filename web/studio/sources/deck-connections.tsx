import type { ReactNode } from "react";
import type { WireConnection } from "../../formats/types.ts";
import { Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import type { Known } from "../pick/connection/known.ts";
import { DOTS, WORDS } from "./cards.ts";
import type { Open } from "./connection-details.tsx";

interface Props {
  known: Known;
  /** What is left to do for one that is gone. */
  said: string;
  open?: Open;
  onOpen: (open: Open) => void;
  children: ReactNode;
}

/** What a connection needs of the user. All of it is done in its form. */
function needOf({ state, signIn }: WireConnection): string | undefined {
  if (state === "key") return "Enter again";
  return state === "out" && !signIn ? "Sign in" : undefined;
}

/** What has decks, with those under it. */
export function DeckConnections({ known, said, open, onOpen, children }: Props) {
  return (
    <Parts>
      {known.note && <Note kind="alert">{known.note}</Note>}
      {said && <Note kind="alert">{said}</Note>}
      <Rows label="Stream Deck">
        {known.connections.flatMap((one) => {
          const kind = known.kinds.find((kind) => kind.for === one.for);
          if (!kind?.decks) return [];
          const words = one.say ?? WORDS[one.state];
          return (
            <Row
              key={one.id}
              state={DOTS[one.state]}
              title={one.title}
              about={kind.title === one.title ? words : `${kind.title} · ${words}`}
              on={open?.id === one.id}
              hint={needOf(one)}
              onOpen={() => onOpen({ id: one.id, for: one.for })}
            />
          );
        })}
      </Rows>
      {children}
    </Parts>
  );
}
