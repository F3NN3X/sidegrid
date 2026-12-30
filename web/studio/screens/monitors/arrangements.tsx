import { useState } from "react";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Row, Rows } from "../../../ui/rows.tsx";
import { useFile } from "../../files/use.ts";
import { say } from "../../frame/messages.tsx";
import { type Arrangement, forget, inWords, putBack, remember, useKeptMonitors } from "../../pick/monitors/kept.ts";
import { DesktopOff } from "../../pick/monitors/off.tsx";
import cards from "../cards.module.css";
import styles from "./arrangements.module.css";

/** Where each monitor is, as Windows' own settings draw it. */
function Drawing({ monitors }: Arrangement) {
  const edge = (of: (one: Arrangement["monitors"][number]) => number, far: (...all: number[]) => number) =>
    far(...monitors.map(of));
  const [left, top] = [edge((m) => m.x, Math.min), edge((m) => m.y, Math.min)];
  const [right, bottom] = [edge((m) => m.x + m.width, Math.max), edge((m) => m.y + m.height, Math.max)];
  const gap = (right - left) / 80;
  return (
    <svg className={styles.drawing} viewBox={`${left} ${top} ${right - left} ${bottom - top}`} aria-hidden="true">
      {monitors.map((m) => (
        <rect
          key={`${m.x} ${m.y}`}
          className={m.x === 0 && m.y === 0 ? styles.main : undefined}
          x={m.x + gap}
          y={m.y + gap}
          width={Math.max(m.width - 2 * gap, 1)}
          height={Math.max(m.height - 2 * gap, 1)}
          rx={gap * 2}
        />
      ))}
    </svg>
  );
}

/** How the monitors were arranged when somebody remembered that, and what puts it back. */
export function Arrangements() {
  const [now, read] = useKeptMonitors();
  const { doc } = useFile("settings");
  const [name, setName] = useState<string>();
  const [said, setSaid] = useState("");
  /** The one that is put back, and the one that is asked about before it goes. */
  const [busy, setBusy] = useState<string>();
  const [going, setGoing] = useState<string>();
  if (!now) return null;
  const isOn = doc?.safety?.desktop === true;

  const act = async (doing: Promise<string | undefined>, done: string) => {
    const why = await doing;
    setSaid(why ?? "");
    if (!why) say(done);
    await read();
    return !why;
  };
  const keep = async (title: string) => {
    if (await act(remember(title), `Remembered “${title}”.`)) setName(undefined);
  };
  const show = async ({ id, title }: Arrangement) => {
    setBusy(id);
    setSaid("");
    await act(putBack(id), `The monitors are as in “${title}”.`);
    setBusy(undefined);
  };
  const aboutOf = (one: Arrangement) =>
    one.now ? "As they are now" : one.missing.length > 0 ? `Not connected: ${one.missing.join(", ")}` : inWords(one);
  return (
    <section data-help="scenes/arrange-the-monitors">
      <div className={cards.head}>
        <h2>Monitors of this PC</h2>
        {name === undefined && !now.say && (
          <Button icon="plus" onClick={() => setName("")}>
            Remember this arrangement
          </Button>
        )}
      </div>
      <p className={cards.remotes}>
        Remember which monitors are on and where each one is, and put it back here or with a scene. Every monitor then
        asks whether to keep it. Without an answer it goes back after 15 seconds.
      </p>
      {now.say && <Note>{now.say}</Note>}
      {said && <Note kind="alert">{said}</Note>}
      {now.kept.length > 0 && <DesktopOff what="Changing the monitors" />}
      {name !== undefined && (
        <form
          className={styles.name}
          onSubmit={(event) => {
            event.preventDefault();
            if (name.trim()) void keep(name.trim());
          }}
        >
          <Text
            autoFocus
            aria-label="Name of the arrangement"
            placeholder="Such as Work or Films"
            maxLength={60}
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
          <Buttons>
            <Button kind="main" type="submit" disabled={!name.trim()}>
              Remember
            </Button>
            <Button onClick={() => setName(undefined)}>Cancel</Button>
          </Buttons>
        </form>
      )}
      {now.kept.length > 0 && (
        <Rows label="Arrangements of the monitors">
          {now.kept.map((one) => (
            <Row
              key={one.id}
              title={one.title}
              about={busy === one.id ? "Answer on one of the monitors…" : aboutOf(one)}
              actions={
                going === one.id ? (
                  <>
                    <Button onClick={() => void act(forget(one.id), `Deleted “${one.title}”.`)}>Delete it</Button>
                    <Button onClick={() => setGoing(undefined)}>Cancel</Button>
                  </>
                ) : (
                  <>
                    <Drawing {...one} />
                    <Button
                      aria-label={`Put back ${one.title}`}
                      disabled={!isOn || one.now || one.missing.length > 0 || busy !== undefined}
                      onClick={() => void show(one)}
                    >
                      Put back
                    </Button>
                    <Button aria-label={`Delete ${one.title}`} onClick={() => setGoing(one.id)}>
                      Delete
                    </Button>
                  </>
                )
              }
            />
          ))}
        </Rows>
      )}
    </section>
  );
}
