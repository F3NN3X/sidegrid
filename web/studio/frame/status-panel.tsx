import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import type {
  Display,
  Displays,
  WireControl,
  WireDisplay,
  WireSourceState,
  WireValueList,
} from "../../formats/types.ts";
import { Choice } from "../../ui/choice.tsx";
import { Dot, type State } from "../../ui/dot.tsx";
import { Field } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { Slider } from "../../ui/slider.tsx";
import { Switch } from "../../ui/switch.tsx";
import { useAround } from "../draw/around.ts";
import type { Doc } from "../files/document.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { theLive } from "../live.ts";
import { ask, send, whyNot } from "../server.ts";
import { look, type useDisplays } from "./displays.ts";
import styles from "./status.module.css";

/** What acts on the displays right now, and how the sources are. */
export function StatusPanel({ displays }: { displays: ReturnType<typeof useDisplays> }) {
  const { doc, file, ...state } = useFile("displays");
  const [said, setSaid] = useState("");
  /** For now: it isn't what the display is set to. */
  const now = async (control: WireControl) => {
    try {
      const answer = await send("POST", "/api/control", control);
      setSaid(answer.ok ? "" : await whyNot(answer));
    } catch {
      setSaid("The server doesn't answer.");
    }
    await look();
  };
  const live = Array.isArray(displays) ? displays.filter((one: WireDisplay) => one.connections > 0) : [];
  const trouble = displays === "gone" ? undefined : troubleOf(state);
  return (
    <>
      {said && <Note kind="alert">{said}</Note>}
      {trouble && <Note kind="alert">{trouble}</Note>}
      {displays === "gone" ? (
        <p>The server doesn't answer. It is asked again and again.</p>
      ) : (
        live.length === 0 && <p>No display is connected now.</p>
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
      <Sources />
    </>
  );
}

interface Props {
  display: WireDisplay;
  own: Display | undefined;
  file: Doc<Displays>;
  onNow: (control: WireControl) => void;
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
        <Field label="Page" hint={own?.page && "It always shows this one, as set in Screens."} across>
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
    </section>
  );
}

/** Those that want to be seen come first. */
const RANK: Record<WireSourceState["state"], number> = { stopped: 0, waiting: 1, ok: 2 };
const DOTS: Record<WireSourceState["state"], State> = { stopped: "warn", waiting: "none", ok: "ok" };
const WORDS: Record<WireSourceState["state"], string> = { stopped: "Not there", waiting: "Waiting", ok: "Answers" };

function wordsOf(reader: string | undefined, state: WireSourceState | undefined): string {
  if (!reader) return "Nothing reads it on this PC";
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
    const all = (list ?? []).map(({ id, title, reader }) => ({
      id,
      title,
      reader,
      state: reader ? states[reader] : undefined,
    }));
    return all.sort((a, b) => rankOf(a.state) - rankOf(b.state) || a.title.localeCompare(b.title));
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
