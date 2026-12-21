import { memo, useEffect, useRef, useState } from "react";
import { connectLive, type Live } from "../engine/values/live.ts";
import type { WireValue, WireValueList } from "../formats/types.ts";
import { ask, onServer } from "./server.ts";

/** How often what is shown is brought up to now, and the list asked for again when a name came that it lacks. */
const EVERY = 500;

const number = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });

/** A value as plain text, with its unit. */
function written(value: unknown, info: WireValue): string {
  if (value === null || value === undefined) return "–";
  if (info.type === "time") return new Date(Number(value)).toLocaleString();
  if (typeof value === "boolean") return value ? "On" : "Off";
  if (typeof value === "number") return `${number.format(value)} ${info.unit ?? info.suffix ?? ""}`.trim();
  if (Array.isArray(value)) return `${value.length} ${info.type === "series" ? "numbers" : "rows"}`;
  return info.map?.[String(value)] ?? String(value);
}

function ago(age: number): string {
  const seconds = Math.round(age / 1000);
  return seconds < 2 ? "now" : `${seconds} s ago`;
}

const Row = memo(function Row(row: { id: string; label: string; value: string; age: string; source: string }) {
  return (
    <tr title={row.id}>
      <td>{row.label}</td>
      <td className="value">{row.value}</td>
      <td>{row.age}</td>
      <td>{row.source}</td>
    </tr>
  );
});

/** Every value there is, as it is now. */
export function Values() {
  const [list, setList] = useState<WireValueList>({ sources: [], values: [] });
  const live = useRef<Live>(undefined);
  const [, setTick] = useState(0);

  useEffect(() => {
    // The names there were when the list was asked for: a source makes some up while it runs.
    let known = new Set<string>();
    let lacks = false;
    const look = async () => {
      lacks = false;
      try {
        const answer = await ask("/api/values");
        if (!answer.ok) return;
        setList((await answer.json()) as WireValueList);
      } catch {
        // It is asked for again when the server is back.
      }
    };
    const stop = onServer(() => {
      known = new Set();
      void look();
      if (live.current) return;
      live.current = connectLive({ url: "/api/live", fetch: (path, options) => ask(String(path), options) });
      live.current.listen("*", (name) => {
        lacks ||= !known.has(name);
        known.add(name);
      });
    });
    const timer = setInterval(() => {
      if (lacks) void look();
      setTick((tick) => tick + 1);
    }, EVERY);
    return () => {
      stop();
      clearInterval(timer);
      live.current?.close();
      live.current = undefined;
    };
  }, []);

  const titles = new Map(list.sources.map((source) => [source.id, source.title]));
  const held = list.values.filter((value) => live.current?.get(value.id) !== undefined);
  if (held.length === 0) return null;
  return (
    <table>
      <thead>
        <tr>
          <th>Value</th>
          <th>Now</th>
          <th>Read</th>
          <th>Source</th>
        </tr>
      </thead>
      <tbody>
        {held.map((value) => (
          <Row
            key={value.id}
            id={value.id}
            label={value.label}
            value={written(live.current?.get(value.id), value)}
            age={ago(live.current?.age(value.id) ?? 0)}
            source={titles.get(value.source) ?? value.source}
          />
        ))}
      </tbody>
    </table>
  );
}
