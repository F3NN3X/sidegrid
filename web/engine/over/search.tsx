// Searching in Spotify, over the page: a field, what is found, and keys where the display has none of its own. The words and what was found
// are in this component and nowhere else, so they go when it closes: by its key, with another page, or after a minute without a touch.
import {
  type FormEvent,
  memo,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { WireFound } from "../../formats/types";
import type { Deed } from "../actions/key";
import { DONE, send } from "../actions/run";
import { touches } from "../actions/use";
import { SymbolElement } from "../elements/symbol/symbol";
import { Icon } from "../icons/icon";
import type { Scope } from "../scope";
import type { Search as Searches } from "../source";
import { Keyboard } from "../typing/keyboard";
import { Panel } from "./panel";

/** The most characters that are searched for, as the server has it. */
const LONGEST = 100;
/** Milliseconds without a touch until it closes, and how often that is looked at. */
const [LEFT, LOOKS] = [60_000, 5000];
/** Milliseconds between two times that the server hears of somebody who types on the device's own keyboard. */
const TOLD = 5000;
/** The room, in px, from which keys and results are there together: beside each other, or one over the other. */
const [BESIDE, OVER] = [900, 400];

type Row = WireFound["found"][number];
const TITLES: Record<Row["kind"], string> = {
  song: "Songs",
  album: "Albums",
  artist: "Artists",
  playlist: "Playlists",
};
const KINDS = Object.keys(TITLES) as Row["kind"][];
const LOGO = { symbol: "music", logo: "spotify", size: "S" } as const;

interface PressGiven {
  scope: Scope;
  does: () => Deed;
  says?: string;
  isTile?: boolean;
  children: ReactNode;
}

/** Something to press that isn't of a widget. `does` stays the same as long as it is for the same. */
const Press = memo(function Press({ scope, does, says, isTile, children }: PressGiven) {
  const ref = useMemo(() => touches(scope.fingers, { tap: does }), [scope, does]);
  const looks = isTile ? { className: "found", "data-part": "tile" } : { className: "button", "data-part": "button" };
  return (
    <button type="button" {...looks} data-size="M" aria-label={says} ref={ref}>
      {children}
    </button>
  );
});

/** One that was found. It is played by its own address, so what is touched is what plays, whatever was searched for since. */
const Found = memo(function Found({ row, scope, searches }: { row: Row; scope: Scope; searches: Searches }) {
  const { uri, title, by, explicit } = row;
  const does = useCallback(
    (): Deed => ({ isSent: true, isOnce: true, run: () => searches.play(scope.card.id, uri) }),
    [searches, scope, uri],
  );
  return (
    <Press scope={scope} does={does} isTile>
      <span className="found-title" data-part="text" dir="auto">
        {title}
      </span>
      {(by || explicit) && (
        <span className="found-by">
          {explicit && (
            <span className="found-explicit" role="img" aria-label="Explicit">
              E
            </span>
          )}
          <span data-part="label" dir="auto">
            {by}
          </span>
        </span>
      )}
    </Press>
  );
});

/** What came of the last search. Undefined: nobody searched yet. */
type Came = { isOn: true } | { why: string } | { rows: Row[] };

const saidOf = (came: Came) => {
  if ("isOn" in came) return "Searching…";
  if ("why" in came) return came.why;
  const { length } = came.rows;
  return length === 0 ? "Nothing found." : `${length} ${length === 1 ? "result" : "results"}`;
};

function Results({ came, scope, searches }: { came: Came; scope: Scope; searches: Searches }) {
  const open = useCallback(
    (): Deed => ({ isSent: true, run: () => send("this.open", { from: "all" }, scope) }),
    [scope],
  );
  const list = useRef<HTMLDivElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: what comes now begins at its top.
  useLayoutEffect(() => {
    if (list.current) list.current.scrollTop = 0;
  }, [came]);
  const rows = "rows" in came ? came.rows : [];
  return (
    <div className="search-results">
      <div className="search-list" ref={list}>
        {rows.length === 0 && (
          <p data-part="label" aria-hidden="true">
            {saidOf(came)}
          </p>
        )}
        {KINDS.map((kind) => {
          const own = rows.filter((row) => row.kind === kind);
          if (own.length === 0) return null;
          return (
            <section key={kind} aria-label={TITLES[kind]}>
              <h2 data-part="title">{TITLES[kind]}</h2>
              {own.map((row) => (
                <Found key={row.uri} row={row} scope={scope} searches={searches} />
              ))}
            </section>
          );
        })}
      </div>
      <Press scope={scope} does={open}>
        <span data-part="text">Open Spotify</span>
      </Press>
    </div>
  );
}

/** How large a node is. */
function useRoom() {
  const [room, setRoom] = useState({ width: 0, height: 0 });
  const ref = useCallback((node: HTMLDivElement | null) => {
    if (!node) return undefined;
    const look = () => setRoom({ width: node.clientWidth, height: node.clientHeight });
    const seen = new ResizeObserver(look);
    seen.observe(node);
    look();
    return () => seen.disconnect();
  }, []);
  return [room, ref] as const;
}

const did = (run: () => void): Deed => ({
  run: async () => {
    run();
    return DONE;
  },
});

export function SearchPanel({ scope, searches }: { scope: Scope; searches: Searches }) {
  const { fingers, opened, source, units } = scope;
  const [words, setWords] = useState("");
  const [came, setCame] = useState<Came>();
  const [hasKeys, setKeys] = useState(!searches.hasKeyboard);
  const [isTyping, setTyping] = useState(true);
  const [room, body] = useRoom();
  const field = useRef<HTMLInputElement>(null);
  const line = useRef<HTMLSpanElement>(null);
  const asked = useRef<AbortController>(undefined);
  /** When somebody typed on the device's own keyboard, which no finger here hears of, and when that was told. */
  const typedAt = useRef(Number.NEGATIVE_INFINITY);
  const toldAt = useRef(Number.NEGATIVE_INFINITY);

  useEffect(() => () => asked.current?.abort(), []);
  useEffect(() => {
    const began = performance.now();
    const timer = setInterval(() => {
      if (performance.now() - Math.max(began, fingers.last, typedAt.current) >= LEFT) opened.hide();
    }, LOOKS);
    return () => clearInterval(timer);
  }, [fingers, opened]);
  // The end of what is typed is what somebody looks at.
  useLayoutEffect(() => {
    if (line.current) line.current.scrollLeft = words ? line.current.scrollWidth : 0;
  }, [words]);

  const put = useCallback((change: (words: string) => string) => {
    setTyping(true);
    setWords((words) => [...change(words)].slice(0, LONGEST).join(""));
  }, []);
  const search = async () => {
    if (words.trim() === "") return;
    asked.current?.abort();
    const mine = new AbortController();
    asked.current = mine;
    field.current?.blur();
    setTyping(false);
    setCame({ isOn: true });
    const { found, why } = await searches.find(scope.card.id, words, mine.signal);
    // Another search began since, or it was closed.
    if (!mine.signal.aborted) setCame(found ? { rows: found } : { why: why ?? "Search failed. Try again." });
  };
  // The keys stay the same while what they do is with the words of now.
  const now = useRef(search);
  now.current = search;
  const go = useCallback(() => did(() => void now.current()), []);
  const clear = useCallback(
    () =>
      did(() => {
        put(() => "");
        field.current?.focus();
      }),
    [put],
  );
  const type = useCallback(() => did(() => setTyping(true)), []);
  const keys = useCallback(() => did(() => setKeys((has) => !has)), []);

  const write = (text: string) => {
    const at = performance.now();
    typedAt.current = at;
    if (at - toldAt.current >= TOLD) {
      toldAt.current = at;
      void source.touch({});
    }
    put(() => text);
  };
  const isBeside = room.width >= BESIDE;
  const hasBoth = isBeside || room.height >= OVER;
  const areKeysThere = isTyping || hasBoth || !came;
  const isFoundThere = came !== undefined && (!hasKeys || !isTyping || hasBoth);

  const typed = hasKeys ? (
    <Press scope={scope} does={type} says={words ? `Change search: ${words}` : "Type a search"}>
      <span
        className="search-words"
        data-part={words ? "text" : "label"}
        data-caret={isTyping ? (words ? "end" : "start") : undefined}
        ref={line}
      >
        {words || "Search in Spotify"}
      </span>
    </Press>
  ) : (
    <input
      ref={field}
      type="search"
      enterKeyHint="search"
      aria-label="Search in Spotify"
      placeholder="Search in Spotify"
      maxLength={LONGEST}
      autoComplete="off"
      autoCorrect="off"
      autoCapitalize="off"
      spellCheck={false}
      value={words}
      onChange={({ currentTarget }) => write(currentTarget.value)}
    />
  );
  const title = (
    <form
      className="search-field"
      onSubmit={(event: FormEvent) => {
        event.preventDefault();
        void search();
      }}
    >
      <SymbolElement spec={LOGO} scope={scope} />
      {typed}
      {words && (
        <Press scope={scope} does={clear}>
          <span data-part="text">Clear</span>
        </Press>
      )}
      {searches.hasKeyboard && (
        <Press scope={scope} does={keys}>
          <span data-part="text">{hasKeys ? "Hide keys" : "Keys"}</span>
        </Press>
      )}
      {!hasKeys && (
        <Press scope={scope} does={go} says="Search">
          <Icon name="search" scope={scope} />
        </Press>
      )}
    </form>
  );
  return (
    <Panel name="Search in Spotify" title={title} close={opened.hide} scope={scope} isLarge>
      <div className="search" data-beside={isBeside ? "" : undefined} ref={body}>
        {isFoundThere && <Results came={came} scope={scope} searches={searches} />}
        {/* There from the start, so that a screen reader hears what comes into it. */}
        <p className="search-said" role="status">
          {came && saidOf(came)}
        </p>
        {hasKeys && (
          <Keyboard
            language={searches.hasKeyboard ? navigator.language : (units.language ?? "en")}
            scope={scope}
            isAway={!areKeysThere}
            typed={(text) => put((words) => (words === "" && text === " " ? "" : words + text))}
            back={() => put((words) => [...words].slice(0, -1).join(""))}
          >
            <Press scope={scope} does={go} says="Search">
              <Icon name="search" scope={scope} />
            </Press>
          </Keyboard>
        )}
      </div>
    </Panel>
  );
}
