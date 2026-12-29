import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import type {
  Display,
  Displays,
  WireControl,
  WireDisplay,
  WireSourceState,
  WireValueList,
} from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Dot, type State } from "../../ui/dot.tsx";
import { Field } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { Slider } from "../../ui/slider.tsx";
import { Switch } from "../../ui/switch.tsx";
import { useAround } from "../draw/around.ts";
import { withPlaces } from "../draw/place.ts";
import type { Doc } from "../files/document.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { theLive } from "../live.ts";
import { isOwn } from "../pick/sensors/own.ts";
import { useWritten } from "../pick/value/written.ts";
import { mute, useAlertsNow } from "../rules/alerts/now.ts";
import { ask } from "../server.ts";
import { control } from "./control.ts";
import type { useDisplays } from "./displays.ts";
import { say } from "./messages.tsx";
import styles from "./status.module.css";

/** What acts on the displays right now, and how the sources are. */
export function StatusPanel({ displays }: { displays: ReturnType<typeof useDisplays> }) {
  const { doc, file, ...state } = useFile("displays");
  const [said, setSaid] = useState("");
  /** For now: it isn't what the display is set to. */
  const now = async (what: WireControl) => {
    const why = await control(what);
    setSaid(why ?? "");
    return why === undefined;
  };
  const live = Array.isArray(displays) ? displays.filter((one: WireDisplay) => one.connections > 0) : [];
  const trouble = displays === "gone" ? undefined : troubleOf(state);
  return (
    <>
      {said && <Note kind="alert">{said}</Note>}
      {trouble && <Note kind="alert">{trouble}</Note>}
      {displays === "gone" ? (
        <p>Server not responding. Retrying automatically.</p>
      ) : (
        live.length === 0 && <p>No displays connected.</p>
      )}
      {live.map((display) => (
        <OnDisplay
          key={display.id}
          display={display}
          own={doc?.displays.find((one) => one.id === display.id)}
          file={file}
          onNow={now}
        />
      ))}
      <Alerts onFail={setSaid} />
      <Sources />
    </>
  );
}

interface Props {
  display: WireDisplay;
  own: Display | undefined;
  file: Doc<Displays>;
  onNow: (control: WireControl) => Promise<boolean>;
}

/** Only what does something on it: one that is held to a page has none to choose, and a screen can be without rules or an island. */
function OnDisplay({ display, own, file, onNow }: Props) {
  const { id, title, page, pages, screen: name } = display;
  const screen = useAround()?.screens.get(name ?? "")?.doc;
  const isWithout = screen?.pages.find((one) => one.id === page)?.island === false;
  const hasIsland = own?.island !== false && screen?.island !== undefined && !screen.island.off && !isWithout;
  const setRules = (rules: false | undefined) =>
    file.change((doc) => ({
      ...doc,
      displays: doc.displays.map((one) => (one.id === id ? { ...one, rules } : one)),
    }));
  return (
    <section className={styles.part} aria-label={title}>
      <h3>{title}</h3>
      {pages.length > 1 && (
        <Field label="Page" hint={own?.page && "Fixed page selected in Screens."} across>
          <Choice
            value={page}
            disabled={own?.page !== undefined || display.locked}
            options={pages.map((one) => ({ value: one.id, title: one.title }))}
            onChange={(event) => onNow({ display: id, page: event.target.value })}
          />
        </Field>
      )}
      <Field label="Brightness" across>
        <Slider unit="%" value={display.brightness} onValue={(dim) => onNow({ display: id, dim })} />
      </Field>
      {own && !own.page && (screen?.rules?.length ?? 0) > 0 && (
        <Field label="Rules change its page" across>
          <Switch
            checked={own.rules !== false}
            onChange={(event) => setRules(event.target.checked ? undefined : false)}
          />
        </Field>
      )}
      {hasIsland && (
        <Field label="Island" across>
          <Switch checked={display.island} onChange={(event) => onNow({ display: id, island: event.target.checked })} />
        </Field>
      )}
      <Buttons>
        {!own?.page && (
          <Button
            icon={display.locked ? "unlock" : "lock"}
            onClick={() => onNow({ display: id, lock: !display.locked })}
          >
            {display.locked ? "Unlock this page" : "Lock this page"}
          </Button>
        )}
        <Button
          icon="redo"
          onClick={async () => {
            if (await onNow({ display: id, reload: true })) say(`Reloading ${title}.`);
          }}
        >
          Reload
        </Button>
      </Buttons>
    </section>
  );
}

/** Quiet for an hour, and the end of that. A mute that was made longer under Rules ends here too. */
function Alerts({ onFail }: { onFail: (why: string) => void }) {
  const now = useAlertsNow("");
  const written = useWritten();
  if (typeof now !== "object") return null;
  const { muted } = now;
  // Without an end it is a time that nobody lives to see.
  const isForever = muted !== undefined && muted > Date.now() + 366 * 24 * 3600_000;
  const quiet = async (how: number | boolean) => onFail((await mute(how)) ?? "");
  return (
    <section className={styles.part} aria-label="Alerts">
      <h3>Alerts</h3>
      {muted !== undefined && (
        <p role="status">
          {isForever ? "Muted until you unmute" : `Muted until ${written(muted, { type: "time", format: "short" })}`}
        </p>
      )}
      <Buttons>
        {muted === undefined ? (
          <Button onClick={() => quiet(60)}>Mute for an hour</Button>
        ) : (
          <Button onClick={() => quiet(false)}>Unmute</Button>
        )}
      </Buttons>
    </section>
  );
}

/** Those that want to be seen come first. */
const RANK: Record<WireSourceState["state"], number> = { stopped: 0, waiting: 1, ok: 2 };
const DOTS: Record<WireSourceState["state"], State> = { stopped: "warn", waiting: "none", ok: "ok" };
const WORDS: Record<WireSourceState["state"], string> = {
  stopped: "Unavailable",
  waiting: "Waiting",
  ok: "Responding",
};

function wordsOf(reader: string | undefined, state: WireSourceState | undefined): string {
  if (!reader) return "No local reader available";
  return state ? (state.say ?? state.note ?? WORDS[state.state]) : WORDS.waiting;
}

function Sources() {
  const [list, setList] = useState<WireValueList["sources"]>();
  useEffect(() => {
    let isOver = false;
    ask("/api/values")
      .then(async (answer) => (answer.ok ? ((await answer.json()) as WireValueList).sources : []))
      .catch(() => [])
      .then((found) => isOver || setList(found));
    return () => {
      isOver = true;
    };
  }, []);
  const live = theLive();
  const states = useSyncExternalStore(live.onStates, live.sources);
  const rows = useMemo(() => {
    const rankOf = (state?: WireSourceState) => (state ? RANK[state.state] : 3);
    // A place of the weather is no source by itself: what reads the weather reads it.
    const own = (list ?? []).filter(({ id }) => !withPlaces(id));
    const all = own.map(({ id, title, reader }) => ({
      id,
      title,
      reader,
      state: reader ? states[reader] : undefined,
    }));
    // A sensor program that nobody asks for by its name has nothing to say.
    const told = all.filter(({ id, state }) => !isOwn(id) || state?.state === "ok" || state?.state === "stopped");
    return told.sort((a, b) => rankOf(a.state) - rankOf(b.state) || a.title.localeCompare(b.title));
  }, [list, states]);
  if (rows.length === 0) return null;
  return (
    <section className={styles.part} aria-label="Data sources">
      <h3>Data sources</h3>
      <ul className={styles.sources}>
        {rows.map(({ id, title, reader, state }) => (
          <li key={id}>
            <Dot state={state ? DOTS[state.state] : "none"} />
            <b>{title}</b>
            <small>{wordsOf(reader, state)}</small>
          </li>
        ))}
      </ul>
    </section>
  );
}
