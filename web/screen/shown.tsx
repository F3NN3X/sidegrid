import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { whyGone } from "../engine/missing.ts";
import type { Drawn } from "../engine/source.ts";
import { Stage } from "../engine/stage.tsx";
import { connectLive, type Live, type LiveStatus } from "../engine/values/live.ts";
import { filled } from "../engine/values/written.ts";
import type { Screen, WireLiveAlert, WireLivePage, WireOwnScreen, WireValue, WireValueList } from "../formats/types.ts";
import { seldom } from "./seldom.ts";
import { ask, send } from "./server.ts";
import { sourceOf } from "./source.ts";

/** What is told of the screen and the values, unless it's the same as before: then nothing is drawn again. */
function newer(before: Drawn | undefined, own: WireOwnScreen, known: WireValue[]): Drawn {
  const isSame = before?.own.version === own.version && JSON.stringify(before.known) === JSON.stringify(known);
  return isSame ? before : { own, known, units: own.units };
}

/** What each value is, or undefined when nobody can say it now. */
async function readKnown(): Promise<WireValue[] | undefined> {
  const values = await ask("/api/values");
  return values.ok ? ((await values.json()) as WireValueList).values : undefined;
}

/** The live connection, what it draws and what it says, until the display is sent away. */
function useShown(gone: () => void) {
  const [live, setLive] = useState<Live>();
  const [drawn, setDrawn] = useState<Drawn>();
  const [page, setPage] = useState<WireLivePage>();
  const [alert, setAlert] = useState<WireLiveAlert>();
  const [status, setStatus] = useState<LiveStatus>("connecting");
  const last = useRef(0);
  const reads = useRef(0);

  const read = useCallback(async () => {
    const mine = ++last.current;
    reads.current++;
    try {
      const [screen, known] = await Promise.all([ask("/api/screen"), readKnown()]);
      if (!screen.ok || !known) return;
      const own = (await screen.json()) as WireOwnScreen;
      // Asked for again since: what comes then is newer than this.
      if (mine === last.current) setDrawn((before) => newer(before, own, known));
    } catch {
      // The connection is gone too, and it is read again when that is back.
    } finally {
      reads.current--;
    }
  }, []);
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
      url: "/api/live",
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
    connection.on("pair", gone);
    connection.onStatus(setStatus);
    setLive(connection);
    return () => connection.close();
  }, [gone, read]);
  const source = useMemo(() => live && sourceOf(live, wondering.wonder), [live, wondering]);
  return { source, drawn, page, alert, status };
}

/** A key for each page. The rail takes its place once it is drawn. */
function Pages({ screen, page }: { screen: Screen; page?: string }) {
  // One that a rail leaves out is opened by a rule, a key or a link.
  const pages = screen.pages.filter((one) => one.rail !== false);
  if (pages.length < 2) return null;
  const shown = screen.pages.find((one) => one.id === page) ?? screen.pages[0];
  return (
    <nav>
      {pages.map(({ id, title }) => (
        <button
          key={id}
          type="button"
          aria-current={id === shown.id ? "page" : undefined}
          onClick={() => void send("/api/touch", { page: id }).catch(() => {})}
        >
          {title}
        </button>
      ))}
    </nav>
  );
}

/** What the display shows. `gone` is called when its key is no good any more. */
export function Shown({ gone }: { gone: () => void }) {
  const { source, drawn, page, alert, status } = useShown(gone);
  const own = drawn?.own;
  // A widget says in its own place that it's gone. The rest is the screen this display was given.
  const cards = [...(own?.screen?.pages.flatMap((page) => page.cards) ?? []), ...(own?.screen?.pinned ?? [])];
  const missing = own?.gone.filter((name) => !cards.some((card) => card.widget === name)) ?? [];
  const says = own ? missing.map((name) => whyGone(name, own)) : [];
  const show = alert?.show;
  return (
    <>
      {own?.screen && <Pages screen={own.screen} page={page?.page ?? undefined} />}
      {source && own?.screen && (
        <Stage source={source} drawn={drawn as Drawn} page={page?.page ?? undefined} alert={show} />
      )}
      {own && !own.screen && (
        <main>
          <h1>No screen</h1>
        </main>
      )}
      <aside>
        {status === "lost" && <p>Not connected.</p>}
        {says.map((say) => (
          <p key={say}>{say}</p>
        ))}
        {show && (
          <p role="alert">
            {show.title} {filled(show.text)}{" "}
            <button type="button" disabled={status !== "open"} onClick={() => send("/api/seen", { id: show.id })}>
              Seen
            </button>
          </p>
        )}
      </aside>
    </>
  );
}
