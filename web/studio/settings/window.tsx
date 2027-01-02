import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Settings, WireAside, WireData } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Text } from "../../ui/field.tsx";
import { Entry } from "../../ui/list.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import type { State } from "../files/document.ts";
import { troubleOf } from "../files/trouble.ts";
import { files, useFile } from "../files/use.ts";
import { Line } from "../form/line.tsx";
import { begin, useAddress } from "../frame/address.ts";
import { inApp, openFolder, restartServer, settingsChanged } from "../frame/app.ts";
import { Beside } from "../frame/beside.tsx";
import { TEXTS, useKeys } from "../frame/keys.ts";
import { wearLook } from "../frame/look.ts";
import { say } from "../frame/messages.tsx";
import { isChosen } from "../frame/network.ts";
import { useServerStatus } from "../frame/server-status.ts";
import { useUnsaved } from "../frame/unsaved.tsx";
import { UpdateCard } from "../frame/update/card.tsx";
import { useWrong } from "../frame/wrong.ts";
import { ask, NOT_THERE, whyNot } from "../server.ts";
import { ROWS as ALL, GROUPS, type Row, search } from "./rows.ts";
import styles from "./settings.module.css";
import { valueAt, withValue } from "./values.ts";
import { WAYS } from "./ways.tsx";

const save = () => files.lastSave();
/** Without a file nobody has chosen anything. */
const NONE: Settings = { format: 1 };

/** Those there are here. */
const ROWS = ALL.filter(({ isOfApp }) => inApp || !isOfApp);
const shown = GROUPS.filter(({ id }) => ROWS.some(({ group }) => group === id));

/** Sidegrid's own settings: groups on the left, and one of them, or what was looked for, on the right. */
export function SettingsWindow() {
  const { file, ...state } = useFile("settings", undefined, NONE);
  // What can't be read can't be changed either. The server goes on with the last good ones.
  const doc = state.is === "broken" ? undefined : state.doc;
  const { section } = useAddress();
  const group = shown.find(({ id }) => id === section) ?? shown[0];
  const [typed, setTyped] = useState("");
  /** The row that was gone to, a new object each time. */
  const [mark, setMark] = useState<{ id: string }>();
  const field = useRef<HTMLInputElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const found = useMemo(() => search(typed, ROWS), [typed]);
  const isSearching = typed.trim() !== "";
  const rows = ROWS.filter((row) => row.group === group?.id);

  useFollowed(state);
  const isStuck = () => file.isUnsaved() && ["gone", "waiting", "refused"].includes(file.state().is);
  useUnsaved("settings", () => isChosen() || isStuck());
  useKeys(({ key, ctrlKey, altKey, metaKey, shiftKey }) => {
    if (altKey || metaKey) return;
    const letter = key.toLowerCase();
    if (ctrlKey && letter === "z") return shiftKey ? file.redo() : file.undo();
    if (ctrlKey && letter === "y") return file.redo();
    // The letter that was typed goes to the field, as the browser gives it to whoever has the focus by then.
    if (!ctrlKey && key.length === 1 && key !== " ") field.current?.focus();
  }, `${TEXTS}, select`);
  useEffect(() => {
    const hear = (event: KeyboardEvent) => {
      if (!event.ctrlKey || event.key.toLowerCase() !== "f" || document.querySelector("dialog[open]")) return;
      event.preventDefault();
      field.current?.select();
    };
    window.addEventListener("keydown", hear);
    return () => window.removeEventListener("keydown", hear);
  }, []);
  useLayoutEffect(() => {
    if (!mark) return;
    const row = page.current?.querySelector<HTMLElement>(`[data-row="${mark.id}"]`);
    row?.scrollIntoView({ block: "center" });
    row?.focus({ preventScroll: true });
  }, [mark]);

  const open = (id: string) => {
    setTyped("");
    setMark(undefined);
    begin(id);
    page.current?.scrollTo(0, 0);
  };
  const goTo = (row: Row) => {
    setTyped("");
    begin(row.group);
    setMark({ id: row.id });
  };
  const tools = (
    <span className={styles.tools}>
      <Button
        kind="bare"
        icon="undo"
        tip="Undo (Ctrl+Z)"
        disabled={!state.canUndo || !doc}
        onClick={() => file.undo()}
      />
      <Button
        kind="bare"
        icon="redo"
        tip="Redo (Ctrl+Y)"
        disabled={!state.canRedo || !doc}
        onClick={() => file.redo()}
      />
    </span>
  );
  return (
    <Beside title="Settings" tools={tools} save={save}>
      <div className={styles.window}>
        <nav className={styles.list} aria-label="Settings categories">
          <Text
            ref={field}
            type="search"
            aria-label="Search settings"
            aria-keyshortcuts="Control+F"
            placeholder="Search"
            value={typed}
            onChange={({ target }) => setTyped(target.value)}
            onKeyDown={(event) => {
              const first = found[0];
              if (event.key === "Enter" && first) goTo(first);
              if (event.key === "Escape") setTyped("");
            }}
          />
          {shown.map(({ id, title, icon }) => (
            <Entry key={id} icon={icon} title={title} on={!isSearching && id === group?.id} onChoose={() => open(id)} />
          ))}
        </nav>
        <div className={styles.side}>
          <Trouble state={state} />
          <div className={styles.page} ref={page}>
            <div className={styles.inner}>
              {isSearching ? (
                <Found rows={found} typed={typed} onChoose={goTo} />
              ) : (
                <>
                  <h2>{group?.title}</h2>
                  {[...new Set(rows.map(({ part }) => part))].map((part) => (
                    <section key={part ?? ""} className={styles.group}>
                      {part && <h3>{part}</h3>}
                      <div className={styles.rows}>
                        {rows
                          .filter((row) => row.part === part)
                          .map((row) => (
                            <OneRow
                              key={row.id}
                              row={row}
                              doc={doc}
                              isMarked={mark?.id === row.id}
                              onValue={(path, value) => file.change((now) => withValue(now, path, value), { as: path })}
                            />
                          ))}
                      </div>
                    </section>
                  ))}
                </>
              )}
            </div>
          </div>
        </div>
      </div>
      <UpdateCard isAfterOnly />
    </Beside>
  );
}

/** What this window and the app do with the settings, as soon as they are others. */
function useFollowed({ doc, is, said }: State<Settings>) {
  const mode = doc?.look?.mode;
  const isRead = doc !== undefined;
  useEffect(() => {
    if (isRead) wearLook(mode);
  }, [isRead, mode]);
  const isSaved = is === "saved" || is === "late";
  // biome-ignore lint/correctness/useExhaustiveDependencies: again for each that is saved.
  useEffect(() => {
    if (isSaved) settingsChanged();
  }, [isSaved, doc]);
  useEffect(() => {
    if (said && said.about !== "changed") say(said.text);
  }, [said]);
}

interface OneProps {
  row: Row;
  doc: Settings | undefined;
  isMarked: boolean;
  onValue: (path: string, value: unknown) => void;
}

function OneRow({ row, doc, isMarked, onValue }: OneProps) {
  const { id, title, hint, path } = row;
  const { control, Whole, isTall, Below } = WAYS[id];
  // As long as the settings can't be read, only what is no setting is here.
  if (path !== undefined && !doc) return null;
  const value = doc && path !== undefined ? valueAt(doc, path) : undefined;
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset would name its one control twice.
    <div
      className={isMarked ? `${styles.row} ${styles.marked}` : styles.row}
      data-row={id}
      role="group"
      aria-label={title}
      tabIndex={-1}
    >
      {Whole && <Whole row={row} isDebug={doc?.debug === true} />}
      {control && path !== undefined && (
        <Line
          label={title}
          hint={hint}
          isTall={isTall}
          onReset={value === undefined ? undefined : () => onValue(path, undefined)}
        >
          {control({ value, onValue: (next) => onValue(path, next) })}
        </Line>
      )}
      {Below && <Below value={value} />}
    </div>
  );
}

function Found({ rows, typed, onChoose }: { rows: Row[]; typed: string; onChoose: (row: Row) => void }) {
  if (rows.length === 0)
    return (
      <Empty icon="search" title={`No settings match “${typed.trim()}”`}>
        <p>For individual screens, displays or data sources, open their settings in Studio.</p>
      </Empty>
    );
  return (
    <>
      <h2 role="status">{rows.length === 1 ? "1 setting" : `${rows.length} settings`}</h2>
      <ul className={styles.found}>
        {rows.map((row) => (
          <li key={row.id}>
            <button type="button" onClick={() => onChoose(row)}>
              <span>
                <b>{row.title}</b>
                <small>{GROUPS.find(({ id }) => id === row.group)?.title}</small>
              </span>
              {row.hint && <small>{row.hint}</small>}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

const FILE = "state/settings.json";
/** What there is without a file: what may be done with this PC stays as it was last. */
const WITHOUT = ["format", "savedBy", "safety"];

const folder = inApp && <Button onClick={() => openFolder("data")}>Open folder</Button>;

/** Seen wherever the page is scrolled to. */
function Trouble({ state }: { state: State<Settings> }) {
  const data = useServerStatus();
  const notes = data?.notes ?? [];
  const aside = data?.aside.filter(({ file }) => file !== FILE) ?? [];
  return (
    <div className={styles.trouble}>
      <Why state={state} data={data} />
      {notes.length > 0 && (
        <Note kind="alert">
          {notes.map((note) => (
            <p key={note}>{note}</p>
          ))}
        </Note>
      )}
      {aside.length > 0 && <Moved files={aside} />}
    </div>
  );
}

/** What the server couldn't use, and where it is now. */
const Moved = ({ files }: { files: WireAside[] }) => (
  <Note>
    <details>
      <summary>
        <b>
          Sidegrid couldn't use {files.length === 1 ? "a file" : `${files.length} files`} and moved{" "}
          {files.length === 1 ? "it" : "them"} out of the way.
        </b>{" "}
        Nothing was deleted.
      </summary>
      <ul className={styles.moved}>
        {files.map(({ file, why, now }) => (
          <li key={now}>
            <code>{file}</code>: {why}
            <br />
            Now in <code data-copy>{now}</code>
          </li>
        ))}
      </ul>
      <p>
        To use one again, quit Sidegrid, repair the file and put it back where it was. Delete those you don't need, and
        they are no longer listed here.
      </p>
      {folder}
    </details>
  </Note>
);

/** Why the settings can't be read or saved now, and what helps. */
function Why({ state, data }: { state: State<Settings>; data: WireData | undefined }) {
  const [why, setWhy] = useState<string>();
  const wrong = useWrong();
  const aside = data?.aside.find(({ file }) => file === FILE);
  const isLater = data?.later.some(({ file }) => file === FILE);
  const back = async () => {
    try {
      const answer = await ask("/api/settings/back", { method: "POST" });
      setWhy(answer.ok ? undefined : await whyNot(answer));
      if (answer.ok) say("Previous working settings restored.");
    } catch {
      setWhy(NOT_THERE);
    }
    files.again();
  };
  const again = <Button onClick={back}>Restore last working settings</Button>;
  if (state.is === "broken" && isLater)
    return (
      <Note kind="alert">
        <p>
          <b>A newer version of Sidegrid saved these settings</b>, and this version can't read all of them. It goes on
          with what it knows, and changes nothing in them.
        </p>
        <p>Update Sidegrid or restore a backup made before the update.</p>
        <Buttons>{folder}</Buttons>
      </Note>
    );
  if (state.is === "broken")
    return (
      <Note kind="alert">
        <p>
          <b>The settings can't be read</b>
          {state.why ? `: ${state.why}.` : "."}
        </p>
        <p>
          Sidegrid goes on with the last good ones, and your displays too. Put those back, or put <code>{FILE}</code>{" "}
          right by hand: it is read again by itself.
        </p>
        {why && <p>{why}</p>}
        <Buttons>
          {again}
          {folder}
        </Buttons>
      </Note>
    );
  const trouble = troubleOf(state);
  if (trouble)
    return (
      <Note kind="alert">
        <p>{trouble}</p>
        {state.is === "gone" && wrong && <p>{wrong}</p>}
        {state.is === "gone" && inApp && <Button onClick={restartServer}>Restart server</Button>}
      </Note>
    );
  // Whatever is chosen since says that the user goes on without it.
  if (aside && state.doc && Object.keys(state.doc).every((key) => WITHOUT.includes(key)))
    return (
      <Note>
        <p>
          <b>Your settings couldn't be read when Sidegrid started, so everything is as usual</b>: {aside.why}. Only
          Safety is as it was.
        </p>
        <p>
          What was in them is kept in <code data-copy>{aside.now}</code>.
        </p>
        {why && <p>{why}</p>}
        <Buttons>
          {again}
          {folder}
        </Buttons>
      </Note>
    );
  return null;
}
