import { type TouchEvent, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Holds, Point } from "../engine/actions/fingers.ts";
import { tuningOf } from "../engine/actions/strokes.ts";
import { atMost } from "../engine/frames.ts";
import { whyGone } from "../engine/missing.ts";
import type { Drawn } from "../engine/source.ts";
import { Stage } from "../engine/stage.tsx";
import { connectLive, type Live, type LiveStatus } from "../engine/values/live.ts";
import type {
  Display,
  WireLiveAlert,
  WireLiveAsk,
  WireLiveFailed,
  WireLiveIsland,
  WireLivePage,
  WireLivePower,
  WireLiveSetup,
  WireOwnScreen,
  WireValue,
  WireValueList,
} from "../formats/types.ts";
import { useDevice } from "./device.ts";
import { Failed } from "./failed.tsx";
import { type Lost, useLost } from "./lost.ts";
import { Marks } from "./marks/marks.tsx";
import { Name } from "./name.tsx";
import { loadAgain, useNightly } from "./nightly.ts";
import { Did } from "./panel/did.ts";
import { Fault } from "./panel/fault.tsx";
import { usePanel } from "./panel/panel.ts";
import { Targets } from "./panel/targets.tsx";
import { useTrouble } from "./panel/trouble.ts";
import { goSecure } from "./secure.ts";
import { seldom } from "./seldom.ts";
import { ask, follow, send } from "./server.ts";
import { useShift } from "./shift.ts";
import { sites } from "./sites/app.ts";
import { sourceOf } from "./source.ts";

/** What is told of the screen and the values, unless it's the same as before: then nothing is drawn again. */
function newer(before: Drawn | undefined, own: WireOwnScreen, known: WireValue[]): Drawn {
  const isSame = before?.own.version === own.version && JSON.stringify(before.known) === JSON.stringify(known);
  return isSame ? before : { own, known, units: own.units };
}

/** What each value is, or undefined when nobody can say it now. */
async function readKnown(signal?: AbortSignal): Promise<WireValue[] | undefined> {
  const values = await ask("/api/values", { signal });
  return values.ok ? ((await values.json()) as WireValueList).values : undefined;
}

/** Milliseconds until a screen that couldn't be read is read again, and until one that doesn't come is given up. */
const [AGAIN, LONGEST] = [3000, 30_000];

/** The live connection, what it draws and what it says, until the display is sent away. */
function useShown(gone: () => void) {
  const [live, setLive] = useState<Live>();
  const [drawn, setDrawn] = useState<Drawn>();
  const [page, setPage] = useState<WireLivePage>();
  const [alert, setAlert] = useState<WireLiveAlert>();
  const [island, setIsland] = useState<WireLiveIsland>();
  const [power, setPower] = useState<WireLivePower>();
  const [setup, setSetup] = useState<WireLiveSetup>();
  const [named, setNamed] = useState<{ title: string }>();
  const [failed, setFailed] = useState<WireLiveFailed>();
  const [asks, setAsks] = useState<WireLiveAsk[]>();
  const [status, setStatus] = useState<LiveStatus>("connecting");
  const last = useRef(0);
  const reads = useRef(0);
  const frames = useRef<string[]>([]);
  const isOpen = useRef(false);
  const again = useRef<ReturnType<typeof setTimeout>>(undefined);

  const read = useCallback(async () => {
    const mine = ++last.current;
    clearTimeout(again.current);
    reads.current++;
    // The server says once that there is another screen. As long as the link is there, nothing else has it read again.
    const later = () => {
      if (mine === last.current && isOpen.current) again.current = setTimeout(() => void read(), AGAIN);
    };
    try {
      const signal = AbortSignal.timeout(LONGEST);
      const [screen, known] = await Promise.all([ask("/api/screen", { signal }), readKnown(signal)]);
      if (!screen.ok || !known) return later();
      const own = (await screen.json()) as WireOwnScreen;
      // Asked for again since: what comes then is newer than this.
      if (mine !== last.current) return;
      frames.current = own.frames ?? [];
      goSecure(own.secure === true);
      setDrawn((before) => newer(before, own, known));
    } catch {
      // When the connection is gone too, it is read again once that is back.
      later();
    } finally {
      reads.current--;
    }
  }, []);
  useEffect(() => {
    // Such as after somebody was in the settings of the device, to install the certificate.
    const seen = () => !document.hidden && !isSecureContext && void read();
    document.addEventListener("visibilitychange", seen);
    return () => document.removeEventListener("visibilitychange", seen);
  }, [read]);
  const wondering = useMemo(
    () =>
      seldom(async () => {
        const mine = last.current;
        const known = await readKnown().catch(() => undefined);
        if (known && mine === last.current) setDrawn((before) => before && newer(before, before.own, known));
        return known?.map((value) => value.id) ?? [];
      }),
    [],
  );
  useEffect(() => wondering.stop, [wondering]);

  useEffect(() => {
    const connection = connectLive({
      // Whatever page it is on, a request of an agent has a place on it (see over/island.tsx).
      url: "/api/live?asks=1",
      fetch: async (path, options) => {
        const answer = await ask(String(path), options);
        if (answer.status === 401) gone();
        // It asked for what another screen names: this one has other values.
        if (answer.status === 403 && reads.current === 0) void read();
        return answer;
      },
    });
    connection.on("screen", () => void read());
    connection.on("page", setPage);
    connection.on("alert", setAlert);
    connection.on("island", setIsland);
    connection.on("power", setPower);
    connection.on("setup", setSetup);
    connection.on("pair", gone);
    connection.on("reload", () => void loadAgain());
    // Another object each time: asked for again, it is there as long again.
    connection.on("name", ({ title }) => setNamed({ title }));
    connection.on("failed", ({ say }) => setFailed({ say }));
    connection.on("asks", ({ asks }) => setAsks(asks));
    connection.on("moved", ({ to }) => follow(to));
    connection.onStatus((status) => {
      setStatus(status);
      isOpen.current = status === "open";
      if (!isOpen.current) clearTimeout(again.current);
      // Nobody can answer now. What is still asked is said again when the link is back.
      if (status === "open") return;
      setAsks(undefined);
      setSetup(undefined);
    });
    setLive(connection);
    return () => {
      isOpen.current = false;
      clearTimeout(again.current);
      connection.close();
    };
  }, [gone, read]);
  const did = useMemo(() => new Did(), []);
  const source = useMemo(
    () => live && did.of(sourceOf(live, wondering.wonder, () => frames.current, sites)),
    [live, wondering, did],
  );
  const says = useMemo(() => ({ alert: alert?.show, lit: alert?.lit, island, asks }), [alert, island, asks]);
  return { source, drawn, page, says, power, setup: setup?.show, named, failed, status, did };
}

/** Milliseconds between two touches that are told: the server only has to know that there is somebody. */
const TOUCHED = 2000;

/** Tells the server of every touch, whatever it is on: a display that is dark lights up, and the rules wait. */
function useTouches(isShut: boolean) {
  // The key that woke it, for as long as it is down.
  const woke = useRef<string>(undefined);
  useEffect(() => {
    let last = Number.NEGATIVE_INFINITY;
    const touched = (event: Event) => {
      const { timeStamp } = event;
      if (!isShut && timeStamp - last < TOUCHED) return;
      last = timeStamp;
      void send("/api/touch", {}).catch(() => {});
    };
    // On a dark display a key only wakes it, as a finger does: nobody chooses what isn't seen.
    const typed = (event: KeyboardEvent) => {
      const isHeld = event.repeat && event.code === woke.current;
      woke.current = isShut || isHeld ? event.code : undefined;
      if (isShut && !event.repeat) touched(event);
      if (woke.current === undefined || (event.key !== "Enter" && event.key !== " ")) return;
      event.preventDefault();
      event.stopPropagation();
    };
    const stop = new AbortController();
    const { signal } = stop;
    addEventListener("pointerdown", touched, { capture: true, passive: true, signal });
    addEventListener("keydown", typed, { capture: true, signal });
    return () => stop.abort();
  }, [isShut]);
}

/** While nobody can say that it is to be lit again, it is. */
const LIT: WireLivePower = { brightness: 100, idle: false };

/**
 * How dark the display is. One that is dimmed because nobody was there, or that shows nothing at all, takes the first touch for itself: nobody presses what isn't seen. It
 * can be lit again while the finger is still down, and then the browser would press what is under it.
 */
function Veil({ power: { brightness }, isShut }: { power: WireLivePower; isShut: boolean }) {
  const [dark, wakes] = [{ opacity: 1 - brightness / 100 }, (event: TouchEvent) => event.preventDefault()];
  return <div className="veil" data-shut={isShut ? "" : undefined} style={dark} onTouchEnd={wakes} />;
}

function Note({ lost: { since, isGone } }: { lost: Lost }) {
  const at = new Date(since).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  return <p>{isGone ? `No connection to Sidegrid. Last seen at ${at}.` : "Not connected."}</p>;
}

/** Pictures a second, when nothing else is set. */
const FPS = 60;

/** What the display is set to, of what this page does itself. Without a screen it is as usual. */
function useSettings({ fps = FPS, cursor, shift, refresh }: Partial<Display>, isThere: boolean) {
  useEffect(() => atMost(fps), [fps]);
  useEffect(() => void document.documentElement.toggleAttribute("data-bare", cursor === false), [cursor]);
  useShift(shift === true);
  useNightly(isThere && refresh !== false);
}

/** What the display shows. `gone` is called when its key is no good any more. */
export function Shown({ gone }: { gone: () => void }) {
  const { source, drawn, page, says, power: told, setup, named, failed, status, did } = useShown(gone);
  const lost = useLost(status);
  const power = told && lost ? LIT : told;
  // Nobody can choose what isn't seen: the first touch only has it lit again.
  const isShut = power?.brightness === 0 || power?.idle === true;
  useTouches(isShut);
  const own = drawn?.own;
  const display = (own?.display ?? {}) as Partial<Display>;
  const tuning = useMemo(() => tuningOf(display.touch), [display.touch]);
  useSettings(display, own !== undefined);
  const cannot = useDevice(display);
  const hasPanel = setup ? setup.reads === true : display.panel !== undefined;
  const isTapTaken = display.gestures?.three?.tap !== undefined;
  const [holds] = useState<Holds>(() => ({}));
  const isHoldTaken = (at: Point) => holds.at?.(at) !== undefined;
  const { panel, isRefused } = usePanel(hasPanel && status === "open", { ...tuning, isTapTaken, isHoldTaken });
  useLayoutEffect(() => {
    if (sites) sites.reading = { ...tuning, isTapTaken, isHoldTaken };
  });
  const trouble = useTrouble(panel, own?.units.clock);
  // A widget says in its own place that it's gone. The rest is the screen this display was given.
  const pinned = own?.screen?.pinned ?? [];
  const cards = [...(own?.screen?.pages.flatMap((page) => page.cards) ?? []), ...pinned];
  const names = [...cards, ...pinned.flatMap(({ rail }) => rail ?? [])].map((one) => "widget" in one && one.widget);
  const missing = own?.gone.filter((name) => !names.includes(name)) ?? [];
  const notes = own ? missing.map((name) => whyGone(name, own, own.screen ? "theme" : "screen")) : [];
  return (
    <>
      {source && own?.screen && (
        <div className="page" data-gone={lost?.isGone ? "" : undefined}>
          <Stage
            source={source}
            drawn={drawn as Drawn}
            page={page?.page ?? undefined}
            says={says}
            isDark={power?.brightness === 0}
            isShut={isShut}
            hides
            holds={holds}
          />
        </div>
      )}
      {own && !own.screen && (
        <main>
          <h1>No screen</h1>
        </main>
      )}
      {!lost && own?.screen && page && <Marks page={page} own={own} hold={tuning.hold} holds={holds} />}
      <aside>
        {lost && <Note lost={lost} />}
        {notes.map((say) => (
          <p key={say}>{say}</p>
        ))}
        {cannot.map((say) => (
          <p key={say}>{say}</p>
        ))}
        <Failed failed={failed} />
        {isRefused && !isShut && (
          <p>Web pages don't respond to touch on this display. Restart Sidegrid to try again.</p>
        )}
        {trouble && !setup && !isShut && <p>{trouble}</p>}
      </aside>
      <Fault
        tuning={tuning}
        show={display.touch?.show ?? []}
        did={did}
        isLinked={status === "open"}
        isTapTaken={isTapTaken}
        panel={panel}
      />
      {power && <Veil power={power} isShut={isShut} />}
      {setup && <Targets show={setup} panel={panel} />}
      <Name named={named} />
    </>
  );
}
