import { useCallback, useEffect, useRef, useState } from "react";
import { connectLive, type Live, type LiveStatus } from "../engine/values/live.ts";
import { filled, written } from "../engine/values/written.ts";
import type {
  WireLiveAlert,
  WireLiveIsland,
  WireLivePage,
  WireLivePower,
  WireOwnScreen,
  WireValue,
  WireValueList,
} from "../formats/types.ts";
import { ask, send } from "./server.ts";

interface Told {
  page?: WireLivePage;
  alert?: WireLiveAlert;
  island?: WireLiveIsland;
  power?: WireLivePower;
}

/** Names with a part that is only known while it runs can't be asked for, but for a whole branch. */
const canBeAsked = (name: string) => !name.slice(0, -1).includes("*");

/** What the screen names and isn't there, in a sentence for each package, and for each thing its package has no more. */
function missing({ gone, lacks }: WireOwnScreen): string[] {
  const one = (name: string) => {
    const [from = "", own = ""] = name.split("/");
    if (!from.includes(".")) return `${name} is gone.`;
    switch (lacks[from]) {
      case "missing":
        return `This screen needs the package ${from}. Install it in Sidegrid.`;
      case "changed":
        return `The files of the package ${from} were changed, so it isn't used. Look at it in Sidegrid.`;
      case "unfit":
        return `This screen isn't used with the version of ${from} that is installed. Sidegrid says what helps.`;
      case "busy":
        return `The package ${from} can't be read now: another program holds its files.`;
      default:
        return `${own} is not in ${from} any more.`;
    }
  };
  return [...new Set(gone.map(one))];
}

/** What the display shows, as plain text: the screen itself is drawn later. `gone` is called when its key is no good any more. */
export function Shown({ gone }: { gone: () => void }) {
  const live = useRef<Live>(undefined);
  const [own, setOwn] = useState<WireOwnScreen>();
  const [known, setKnown] = useState<WireValue[]>([]);
  const [told, setTold] = useState<Told>({});
  const [status, setStatus] = useState<LiveStatus>("connecting");
  const last = useRef(0);
  const [, setTick] = useState(0);

  const read = useCallback(async () => {
    const mine = ++last.current;
    try {
      const [screen, values] = await Promise.all([ask("/api/screen"), ask("/api/values")]);
      if (!screen.ok || !values.ok) return;
      const own = (await screen.json()) as WireOwnScreen;
      const list = (await values.json()) as WireValueList;
      // Asked for again since: what comes then is newer than this.
      if (mine !== last.current) return;
      setOwn(own);
      setKnown(list.values);
    } catch {
      // The connection is gone too, and it is read again when that is back.
    }
  }, []);

  useEffect(() => {
    const connection = connectLive({
      url: "/api/live",
      fetch: async (path, options) => {
        const answer = await ask(String(path), options);
        if (answer.status === 401) gone();
        // It asked for what another screen names: this one has other values.
        if (answer.status === 403) void read();
        return answer;
      },
    });
    live.current = connection;
    const tell = (more: Told) => setTold((before) => ({ ...before, ...more }));
    connection.on("screen", () => void read());
    connection.on("page", (page) => tell({ page }));
    connection.on("alert", (alert) => tell({ alert }));
    connection.on("island", (island) => tell({ island }));
    connection.on("power", (power) => tell({ power }));
    connection.on("pair", gone);
    connection.onStatus(setStatus);
    return () => connection.close();
  }, [gone, read]);

  useEffect(() => {
    const again = () => setTick((tick) => tick + 1);
    const stops = own?.values.filter(canBeAsked).map((name) => live.current?.listen(name, again));
    return () => {
      for (const stop of stops ?? []) stop?.();
    };
  }, [own]);

  const { page, alert, island, power } = told;
  const pages = own?.screen?.pages ?? [];
  const show = alert?.show;
  return (
    <main>
      <h1>{own?.screen?.title ?? "No screen"}</h1>
      {status === "lost" && <p>Not connected.</p>}
      {(own ? missing(own) : []).map((say) => (
        <p key={say}>{say}</p>
      ))}
      <p>
        Page: {pages.find((p) => p.id === page?.page)?.title ?? "none"} ({page?.why}
        {page?.locked && ", locked"})
      </p>
      {page?.waits !== undefined && (
        <p>
          The rules wait until {new Date(page.waits).toLocaleTimeString()}.{" "}
          <button type="button" onClick={() => send("/api/touch", { end: true })}>
            Go on
          </button>
        </p>
      )}
      <p>
        {pages.map((p) => (
          <button key={p.id} type="button" onClick={() => send("/api/touch", { page: p.id })}>
            {p.title}
          </button>
        ))}
      </p>
      {show && (
        <p role="alert">
          {show.title} {filled(show.text)}{" "}
          <button type="button" disabled={status !== "open"} onClick={() => send("/api/seen", { id: show.id })}>
            Seen
          </button>
        </p>
      )}
      {island?.show && !island.hidden && <p>Island: {filled(island.show.text)}</p>}
      {power && power.brightness < 100 && <p>Brightness: {power.brightness} %</p>}
      <dl>
        {known
          .filter((value) => live.current?.get(value.id) !== undefined)
          .map((value) => (
            <div key={value.id}>
              <dt>{value.label}</dt>
              <dd>{written(live.current?.get(value.id), value)}</dd>
            </div>
          ))}
      </dl>
    </main>
  );
}
