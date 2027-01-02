import { useEffect, useId, useMemo, useState, useSyncExternalStore } from "react";
import { flushSync } from "react-dom";
import type { WireConnectionKind, WireConnectionKinds } from "../../../formats/types.ts";
import { Dialog } from "../../../ui/dialog.tsx";
import { Text } from "../../../ui/field.tsx";
import { useAround } from "../../draw/around.ts";
import { isEditor } from "../../editor.ts";
import { useFile } from "../../files/use.ts";
import { useAlertsNow } from "../../rules/alerts/now.ts";
import { ask } from "../../server.ts";
import { useDisplays } from "../displays.ts";
import { keep, kept } from "../kept.ts";
import styles from "./dialog.module.css";
import { finder, type Thing } from "./find.ts";
import { uncovered } from "./offers.ts";
import { rightNow } from "./right-now.ts";
import { allThings } from "./things.ts";

const RECENT = "search.recent";
/** As high as a line is, in px. */
const LINE = 40;
/** As much as a dialog takes of the window, and what is in this one beside its lines: less in a low window (ui/dialog.module.css). */
const [HIGH, REST, REST_LOW, LOW] = [0.88, 186, 166, 640];
const roomNow = () => innerHeight * HIGH - (innerHeight > LOW ? REST : REST_LOW);
const onResize = (call: () => void) => {
  window.addEventListener("resize", call);
  return () => window.removeEventListener("resize", call);
};
const [LEAST, MOST] = [3, 10];

function recentIds(): string[] {
  try {
    const ids: unknown = JSON.parse(kept(RECENT) ?? "[]");
    return Array.isArray(ids) ? ids : [];
  } catch {
    return [];
  }
}

function useKinds() {
  const [kinds, setKinds] = useState<readonly WireConnectionKind[]>([]);
  useEffect(() => {
    // Without them nothing new can be connected from here.
    ask("/api/connection-kinds")
      .then(async (answer) => answer.ok && setKinds(((await answer.json()) as WireConnectionKinds).kinds))
      .catch(() => {});
  }, []);
  return kinds;
}

/** What can be done on the displays and with the alerts, as the server says they are. */
function useAllNow() {
  const displays = useDisplays();
  const { doc: own } = useFile("displays");
  const alerts = useAlertsNow("");
  const isMuted = typeof alerts === "object" ? alerts.muted !== undefined : undefined;
  return useMemo(
    () => rightNow({ displays: typeof displays === "object" ? displays : [], own, isMuted }),
    [displays, own, isMuted],
  );
}

const NONE: Thing[] = [];
/** Another PC does none of it. */
const useRightNow = isEditor ? () => NONE : useAllNow;

interface Props {
  onClose: () => void;
  onShortcuts: () => void;
}

export default function Search({ onClose, onShortcuts }: Props) {
  const around = useAround();
  const kinds = useKinds();
  const now = useRightNow();
  const [asked, setAsked] = useState("");
  const [at, setAt] = useState(0);
  const [recent] = useState(recentIds);
  const id = useId();
  const all = useMemo(() => allThings(around, kinds, onShortcuts, now), [around, kinds, onShortcuts, now]);
  const find = useMemo(() => finder(all), [all]);
  const room = useSyncExternalStore(onResize, roomNow);
  const fits = Math.max(LEAST, Math.min(MOST, Math.floor(room / LINE)));
  const found = useMemo(() => {
    if (asked.trim()) return find(asked);
    const last = recent.flatMap((one) => all.filter((thing) => thing.id === one));
    const rest = all.filter((thing) => (thing.kind === "Do" || thing.kind === "Section") && !last.includes(thing));
    return [...last, ...rest];
  }, [asked, find, all, recent]);
  const shown = found.slice(0, fits);
  const more = asked.trim() ? found.length - shown.length : 0;
  const on = Math.min(at, shown.length - 1);

  const run = (thing: Thing) => {
    keep(RECENT, JSON.stringify([thing.id, ...recent.filter((one) => one !== thing.id)].slice(0, MOST)));
    // Gone first: the focus is back where it was, and a question can come over the page.
    flushSync(onClose);
    if (thing.kind === "Page" || thing.kind === "Screen") uncovered();
    thing.run();
  };
  return (
    <Dialog title="Search" isWide onClose={onClose}>
      <Text
        role="combobox"
        aria-label="Search screens, widgets, values and commands"
        aria-expanded={shown.length > 0}
        aria-controls={id}
        aria-autocomplete="list"
        aria-activedescendant={shown[on] && `${id}-${on}`}
        placeholder="Search screens, widgets, values or commands"
        autoComplete="off"
        spellCheck={false}
        value={asked}
        onChange={({ target }) => {
          setAsked(target.value);
          setAt(0);
        }}
        onKeyDown={(event) => {
          // This key is for what is being composed.
          if (event.nativeEvent.isComposing) return;
          const to = { ArrowDown: on + 1, ArrowUp: on - 1 }[event.key];
          if (to !== undefined) setAt((to + shown.length) % Math.max(1, shown.length));
          else if (event.key === "Enter" && shown[on]) run(shown[on]);
          else return;
          event.preventDefault();
        }}
      />
      <div id={id} role="listbox" aria-label="Search results" className={styles.found}>
        {shown.map((thing, i) => (
          // biome-ignore lint/a11y/useKeyWithClickEvents: the keys are heard in the field, which names the one they are on.
          <div
            key={thing.id}
            id={`${id}-${i}`}
            role="option"
            tabIndex={-1}
            aria-selected={i === on}
            onPointerMove={() => setAt(i)}
            onClick={() => run(thing)}
          >
            <span>{thing.title}</span>
            {thing.about && <small>{thing.about}</small>}
            <em>{thing.kind === "Do" ? "Command" : thing.kind}</em>
          </div>
        ))}
      </div>
      <p className={styles.more} role="status">
        {asked.trim() && shown.length === 0 ? "No results. Try another search." : more > 0 ? `and ${more} more` : ""}
      </p>
    </Dialog>
  );
}
