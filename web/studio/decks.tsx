import { type FormEvent, useCallback, useEffect, useRef, useState } from "react";
import { pressKey, type SendCommand } from "../engine/actions/press.ts";
import { connectLive, type Live } from "../engine/values/live.ts";
import type { WireConnection, WireDeck } from "../formats/types.ts";
import { ask, onServer, send, whyNot } from "./server.ts";

/** A row of deck.decks. */
interface Deck {
  id: string;
  name: string;
  columns: number;
  rows: number;
  state: "ready" | "waiting" | "away" | "wrong";
}

/** A row of deck.<id>.keys: every place of the grid, also an empty one. */
interface Key {
  id: string;
  title: string | null;
  picture: string | null;
}

const WORDS: Record<Deck["state"], string> = {
  ready: "Ready",
  waiting: "Waiting",
  away: "The Stream Deck app isn't running",
  wrong: "Doesn't work",
};
const SIDES = { type: "number", min: 1, max: 8, required: true };

const sendCommand: SendCommand = async (command, last) => {
  const options = { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(command) };
  // The last word gets there also when the page closes.
  return (await ask("/api/do", { ...options, keepalive: last })).ok;
};

/** A picture of the server, which is given only to who has the token. */
function usePicture(address: string | null) {
  const [shown, setShown] = useState<string>();
  useEffect(() => {
    let own: string | undefined;
    let isOver = false;
    const read = async () => {
      if (!address) return setShown(undefined);
      const answer = await ask(address);
      if (!answer.ok || isOver) return;
      const picture = await answer.blob();
      if (isOver) return;
      own = URL.createObjectURL(picture);
      setShown(own);
    };
    // Another one comes when the key changes.
    read().catch(() => {});
    return () => {
      isOver = true;
      if (own) URL.revokeObjectURL(own);
    };
  }, [address]);
  return shown;
}

/** A key that is down for as long as a finger, the mouse, or Enter or the space bar is on it. */
function KeyButton({ of, live, item, isReady }: { of: Deck; live: Live; item: Key; isReady: boolean }) {
  const picture = usePicture(item.picture);
  const finger = useRef<() => void>(undefined);
  const up = useCallback(() => {
    finger.current?.();
    finger.current = undefined;
  }, []);
  const down = () => {
    up();
    finger.current = pressKey(sendCommand, live.connection(), of.id, item.id);
  };
  // Also when it can't be pressed any more, or isn't there.
  useEffect(() => {
    if (!isReady) up();
    return up;
  }, [isReady, up]);
  const isKey = (key: string) => key === "Enter" || key === " ";
  const name = item.title?.replaceAll("\n", " ") || `Key ${Number(item.id) + 1}`;
  return (
    <button
      type="button"
      className="deck-key"
      aria-label={name}
      title={name}
      disabled={!isReady}
      onPointerDown={(event) => event.button === 0 && down()}
      onPointerUp={up}
      onPointerLeave={up}
      onPointerCancel={up}
      onKeyDown={(event) => {
        if (!isKey(event.key)) return;
        // Without this it is a click too.
        event.preventDefault();
        if (!event.repeat) down();
      }}
      onKeyUp={(event) => {
        if (isKey(event.key)) event.preventDefault();
        up();
      }}
      // A screen reader only clicks, and has no pointer.
      onClick={(event) => {
        if (event.detail !== 0) return;
        down();
        up();
      }}
      onBlur={up}
      onContextMenu={(event) => event.preventDefault()}
    >
      {picture ? <img src={picture} alt="" draggable={false} /> : item.title}
    </button>
  );
}

function OneDeck({ deck, keys, live, onAct }: { deck: Deck; keys: Key[]; live: Live; onAct: Act }) {
  // What the keys would be lost by. It is asked first.
  const [asked, setAsked] = useState<"forget" | WireDeck>();
  const own = `/api/decks/${deck.id}`;
  const change = (body: WireDeck) => {
    setAsked(undefined);
    void onAct(() => send("PUT", own, body));
  };
  const save = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const typed = new FormData(event.currentTarget);
    const body: WireDeck = {
      name: String(typed.get("name") ?? ""),
      columns: Number(typed.get("columns")),
      rows: Number(typed.get("rows")),
    };
    // The server takes these for the same name too.
    const isSame = body.name?.trim().toLowerCase() === deck.name.toLowerCase();
    if (isSame) change(body);
    else setAsked(body);
  };
  return (
    <li>
      <form onSubmit={save} aria-label={deck.name}>
        <label>
          Name <input name="name" defaultValue={deck.name} maxLength={40} autoComplete="off" required />
        </label>{" "}
        <label>
          Columns <input name="columns" defaultValue={deck.columns} {...SIDES} />
        </label>{" "}
        <label>
          Rows <input name="rows" defaultValue={deck.rows} {...SIDES} />
        </label>{" "}
        <button type="submit">Save</button>{" "}
        {typeof asked === "object" ? (
          <>
            Rename {deck.name} to {asked.name}? The Stream Deck app gets a new deck for it, and the keys on this one are
            lost.{" "}
            <button type="button" onClick={() => change(asked)}>
              Rename
            </button>{" "}
            <button type="button" onClick={() => setAsked(undefined)}>
              Keep
            </button>
          </>
        ) : asked ? (
          <>
            Forget {deck.name}? It goes in the Stream Deck app too, with the keys on it.{" "}
            <button type="button" onClick={() => void onAct(() => ask(own, { method: "DELETE" }))}>
              Forget
            </button>{" "}
            <button type="button" onClick={() => setAsked(undefined)}>
              Keep
            </button>
          </>
        ) : (
          <button type="button" onClick={() => setAsked("forget")}>
            Forget
          </button>
        )}{" "}
        {WORDS[deck.state]}
      </form>
      <div className="deck" style={{ gridTemplateColumns: `repeat(${deck.columns}, 4.5rem)` }}>
        {keys.map((key) => (
          <KeyButton key={key.id} of={deck} live={live} item={key} isReady={deck.state === "ready"} />
        ))}
      </div>
    </li>
  );
}

type Act = (asked: () => Promise<Response>) => Promise<void>;

/** All values of the Stream Deck, as they are now. */
function useDecks() {
  const [live, setLive] = useState<Live>();
  const [values, setValues] = useState<ReadonlyMap<string, unknown>>(new Map());
  useEffect(() => {
    let own: Live | undefined;
    const stop = onServer(() => {
      if (own) return;
      own = connectLive({ url: "/api/live", fetch: (path, options) => ask(String(path), options) });
      own.listen("deck.*", (name, value) => setValues((now) => new Map(now).set(name, value)));
      setLive(own);
    });
    return () => {
      stop();
      own?.close();
    };
  }, []);
  return { live, values };
}

/** The virtual decks in the Stream Deck app, with the keys that are on them. */
export function Decks({ connection, onChange }: { connection: WireConnection; onChange: () => void }) {
  const { live, values } = useDecks();
  const [said, setSaid] = useState("");
  const act: Act = async (asked) => {
    setSaid("");
    try {
      const answer = await asked();
      if (!answer.ok) setSaid(await whyNot(answer));
    } catch {
      setSaid("The server doesn't answer.");
    }
    onChange();
  };
  // Saved again as it is, the app is asked again.
  const pair = () => act(() => send("PUT", `/api/connections/${connection.id}`, { for: connection.for }));
  const decks = (values.get("deck.decks") as Deck[] | null) ?? [];
  if (connection.state === "off") return null;
  return (
    <section aria-label="Decks">
      <h3>Decks</h3>
      <button type="button" onClick={() => void act(() => send("POST", "/api/decks", {}))}>
        Add a deck
      </button>{" "}
      <button type="button" onClick={() => void pair()}>
        Pair
      </button>
      {said && <p role="alert">{said}</p>}
      <ul className="decks">
        {live &&
          decks.map((deck) => (
            <OneDeck
              // What was changed somewhere else is in its fields too.
              key={JSON.stringify([deck.id, deck.name, deck.columns, deck.rows])}
              deck={deck}
              keys={(values.get(`deck.${deck.id}.keys`) as Key[] | null) ?? []}
              live={live}
              onAct={act}
            />
          ))}
      </ul>
    </section>
  );
}
