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
import { useWrong } from "../frame/wrong.ts";
import { choose, isElsewhere, move, stay, useNetwork, wantedOf } from "./draft.ts";
import type { Row } from "./rows.ts";

const FIRST = 1024;
const LAST = 65534;

/** Again when the file says something else. */
const useWanted = () => useNetwork(useFile("settings").doc?.network);

function connected(displays: ReturnType<typeof useDisplays>): string {
  if (!Array.isArray(displays)) return "";
  const live = displays.filter(({ connections }) => connections > 0).length;
  if (displays.length === 0) return "There is no display yet.";
  return `${live} of ${displays.length === 1 ? "1 display is" : `${displays.length} displays are`} connected.`;
}

export function Running({ row }: { row: Row }) {
  const { now } = useNetwork();
  const displays = useDisplays();
  const wrong = useWrong();
  const isGone = displays === "gone";
  const again = inApp && (
    <Button onClick={restartServer} aria-label="Start the server again">
      Start again
    </Button>
  );
  const here = now && `http://localhost:${now.port}`;
  const others = now?.others && now.pc ? `, and on other devices http://${now.pc.toLowerCase()}:${now.port}` : "";
  return (
    <>
      <Rows label={row.title}>
        <Shown
          state={isGone ? "bad" : now ? "ok" : "none"}
          title={isGone ? "The server doesn't answer" : now ? `Running at port ${now.port}` : "Asking the server…"}
          about={
            isGone
              ? (wrong ?? "It is asked again and again.")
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
  const [words = ""] = does.length > 1 ? ["do both"] : does;
  return (
    <div ref={own}>
      <Note kind="status">
        {to.others && !now.others && (
          <>
            <p>
              Every device in your network can then open a page of Sidegrid. It sees nothing of yours until you let it
              in by its code. What goes over the network can be read by others in it, so only do this in one that you
              trust.
            </p>
            <p>Windows asks once whether Sidegrid may be reached. Allow it for private networks.</p>
          </>
        )}
        {!to.others && now.others && (
          <p>The displays on other devices then have no connection. Those on this PC go on.</p>
        )}
        {isOther && (
          <>
            <p>
              The displays that are on, and this window, go to port {to.port} by themselves. A display that is off now
              needs the new address, and has to be let in again by its code. Bookmarks and other programs need the new
              address too.
            </p>
            <p>
              A remote keeps its key. Until you give it the new address, it sends that key to whatever program has port{" "}
              {now.port} by then. If you don't trust that, send the remote away under Screens and let it in again: it
              gets a new key.
            </p>
          </>
        )}
        <p>The server listens anew for it, so the displays stand still for a moment.</p>
        <Buttons>
          <Button kind="main" disabled={isMoving} onClick={() => void move(to)}>
            {`${words.charAt(0).toUpperCase()}${words.slice(1)}`}
          </Button>
          <Button disabled={isMoving} onClick={stay}>
            Leave it as it is
          </Button>
        </Buttons>
      </Note>
    </div>
  );
}
