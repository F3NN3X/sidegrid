import { useEffect, useRef } from "react";
import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { NumberField } from "../../ui/number.tsx";
import { Rows, Row as Shown } from "../../ui/rows.tsx";
import { Switch } from "../../ui/switch.tsx";
import { useFile } from "../files/use.ts";
import { Line } from "../form/line.tsx";
import { inApp, restartServer } from "../frame/app.ts";
import { useDisplays } from "../frame/displays.ts";
import { choose, forOthers, isElsewhere, move, stay, useNetwork, wantedOf } from "../frame/network.ts";
import { useWrong } from "../frame/wrong.ts";
import type { Row } from "./rows.ts";

const FIRST = 1024;
const LAST = 65534;

/** Again when the file says something else. */
const useWanted = () => useNetwork(useFile("settings").doc?.network);

function connected(displays: ReturnType<typeof useDisplays>): string {
  if (!Array.isArray(displays)) return "";
  const live = displays.filter(({ connections }) => connections > 0).length;
  if (displays.length === 0) return "No displays yet.";
  return `${live} of ${displays.length === 1 ? "1 display is" : `${displays.length} displays are`} connected.`;
}

export function Running({ row }: { row: Row }) {
  const { now } = useNetwork();
  const displays = useDisplays();
  const wrong = useWrong();
  const isGone = displays === "gone";
  const again = inApp && (
    <Button onClick={restartServer} aria-label="Restart server">
      Restart
    </Button>
  );
  const here = now && `http://localhost:${now.port}`;
  const there = forOthers(now);
  const secure = there?.https ? `, or with the certificate ${there.https}` : "";
  const others = there ? `, and on other devices ${there.http}${secure}` : "";
  return (
    <>
      <Rows label={row.title}>
        <Shown
          state={isGone ? "bad" : now ? "ok" : "none"}
          title={isGone ? "Server not responding" : now ? `Running on port ${now.port}` : "Checking server…"}
          about={
            isGone
              ? (wrong ?? "Retrying automatically.")
              : now && `On this PC it is ${here}${others}. ${connected(displays)}`
          }
          actions={again}
        />
      </Rows>
      <small>{row.hint}</small>
    </>
  );
}

export function Others({ row }: { row: Row }) {
  const state = useWanted();
  const wanted = wantedOf(state);
  return (
    <Line label={row.title} hint={row.hint}>
      <Switch
        checked={wanted?.others === true}
        disabled={!wanted || state.isMoving}
        onChange={({ target }) => choose({ others: target.checked })}
      />
    </Line>
  );
}

export function Port({ row }: { row: Row }) {
  const state = useWanted();
  const wanted = wantedOf(state);
  const usual = state.now?.usual;
  return (
    <>
      <Line
        label={row.title}
        hint={row.hint}
        onReset={wanted && wanted.port !== usual ? () => choose({ port: usual }) : undefined}
      >
        <NumberField
          value={wanted?.port}
          min={FIRST}
          max={LAST}
          disabled={!wanted || state.isMoving}
          onValue={(port) => port !== undefined && choose({ port: Math.round(port) })}
        />
      </Line>
      {isElsewhere(state) && <Move state={state} />}
      {state.why && <Note kind="alert">{state.why}</Note>}
    </>
  );
}

/** What it means, and the button that does it. */
function Move({ state }: { state: ReturnType<typeof useNetwork> }) {
  const to = wantedOf(state);
  const { now, isMoving } = state;
  const own = useRef<HTMLDivElement>(null);
  // It comes under what was pressed, and that can be the end of a small window.
  useEffect(() => {
    own.current?.scrollIntoView({ block: "nearest" });
  }, []);
  if (!to || !now) return null;
  const isOther = to.port !== now.port;
  const does = [
    to.others === now.others ? "" : to.others ? "let other devices connect" : "let only this PC connect",
    isOther ? `move to port ${to.port}` : "",
  ].filter(Boolean);
  const [words = ""] = does.length > 1 ? ["Apply both changes"] : does;
  return (
    <div ref={own}>
      <Note kind="status">
        {to.others && !now.others && (
          <>
            <p>
              Every device in your network can then open a page of Sidegrid. It sees nothing of yours until you pair it
              with its code. What goes over the network can be read by others in it, so only do this in one that you
              trust.
            </p>
            <p>Windows asks once whether Sidegrid may be reached. Allow it for private networks.</p>
          </>
        )}
        {!to.others && now.others && <p>Other devices will disconnect. Displays on this PC will keep working.</p>}
        {isOther && (
          <>
            <p>
              The displays that are on, and this window, go to port {to.port} by themselves. A display that is off now
              needs the new address, and has to be paired again with its code. Bookmarks and other programs need the new
              address too.
            </p>
            <p>
              Remotes, such as a Stream Deck or a script, also need the new port. A remote that doesn't switch
              automatically must be paired again with its code. Its old key stops working, because another program can
              then use port {now.port}.
            </p>
          </>
        )}
        <p>Displays will pause briefly while the server reconnects.</p>
        <Buttons>
          <Button kind="main" disabled={isMoving} onClick={() => void move(to)}>
            {`${words.charAt(0).toUpperCase()}${words.slice(1)}`}
          </Button>
          <Button disabled={isMoving} onClick={stay}>
            Cancel
          </Button>
        </Buttons>
      </Note>
    </div>
  );
}
