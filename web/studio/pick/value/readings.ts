import { type RefObject, useEffect, useRef } from "react";
import type { WireHistory } from "../../../formats/types.ts";
import { theLive } from "../../live.ts";
import { ask } from "../../server.ts";
import type { Reading } from "./steps.ts";

/** What is drawn of a value: on is 1 and off is 0. */
const numberOf = (value: unknown) => {
  if (typeof value === "boolean") return Number(value);
  return typeof value === "number" && Number.isFinite(value) ? value : null;
};

async function kept(id: string, minutes: number): Promise<Reading[]> {
  const answer = await ask(`/api/history?${new URLSearchParams({ name: id, span: String(minutes) })}`);
  if (!answer.ok) return [];
  const { to, points } = (await answer.json()) as WireHistory;
  // By the page's clock.
  const off = Date.now() - to;
  return points.map(([at, , mean]) => ({ at: (at ?? 0) + off, value: mean ?? null }));
}

/**
 * Fills `readings` with the last minutes of a number or a switch: what was kept of it when it has a history, and from then on each change.
 * `onKept`: what was kept is there. Returns how to stop.
 */
export function follow(
  readings: { current: Reading[] },
  id: string,
  history: boolean | undefined,
  minutes: number,
  onKept?: () => void,
): () => void {
  let isOver = false;
  readings.current = [];
  const stop = theLive().listen(id, (_, next) => {
    const at = Date.now();
    const from = readings.current.findLastIndex((one) => one.at <= at - minutes * 60_000);
    // The last from before is what it was when that began.
    readings.current = [...readings.current.slice(Math.max(from, 0)), { at, value: numberOf(next) }];
  });
  if (history)
    kept(id, minutes)
      .then((before) => {
        const first = readings.current[0]?.at ?? Date.now();
        if (isOver) return;
        readings.current = [...before.filter(({ at }) => at < first), ...readings.current];
        onKept?.();
      })
      // Then it begins now.
      .catch(() => {});
  return () => {
    isOver = true;
    stop();
  };
}

/** The same for as long as something is shown. Whoever shows it draws it again. */
export function useReadings(id: string, history: boolean | undefined, minutes: number): RefObject<Reading[]> {
  const readings = useRef<Reading[]>([]);
  useEffect(() => follow(readings, id, history, minutes), [id, history, minutes]);
  return readings;
}
