import { useEffect, useMemo, useRef, useState } from "react";
import type { WireConnection, WireConnections, WireSensorProgram, WireSensorPrograms } from "../../../formats/types.ts";
import { again, useKnown, wonder } from "../../draw/around.ts";
import { theLive } from "../../live.ts";
import { ask } from "../../server.ts";
import { isBeside, TITLES, type Which, whichOf } from "../sensors/how.ts";
import { OTHER_PCS, OWN } from "../sensors/own.ts";
import { useStates } from "../sensors/states.ts";
import styles from "./hidden.module.css";

/** Milliseconds after which another PC that gives nothing isn't waited for any more. */
const PATIENCE = 8000;

/** Reads the values of a source for as long as this is there, so that they can be chosen. Whether there are any yet. */
function useRead(source: string): boolean {
  const known = useKnown();
  const names = useRef(new Set<string>());
  names.current = useMemo(() => new Set(known?.map(({ id }) => id)), [known]);
  useEffect(() => theLive().listen(`${source}.*`, (name) => names.current.has(name) || wonder(name)), [source]);
  return known?.some((value) => value.source === source) ?? false;
}

function Other({ which }: { which: Which }) {
  const source = OWN[which];
  const state = useStates()[source];
  if (useRead(source)) return null;
  return (
    <p className={styles.hidden} role="status">
      {state?.state === "stopped" ? state.say : `Reading ${TITLES[which]}…`}
    </p>
  );
}

const connections = (): Promise<readonly WireConnection[]> =>
  ask("/api/connections")
    .then(async (answer) => (answer.ok ? ((await answer.json()) as WireConnections).connections : []))
    .catch(() => []);

/** The same of another PC. How that one is doing is said at its connection. */
function OtherPc({ id, title }: { id: string; title: string }) {
  const [said, setSaid] = useState<string>();
  const hasSome = useRead(`${OTHER_PCS}.${id}`);
  useEffect(() => {
    if (hasSome) return;
    let isOver = false;
    const timer = setTimeout(async () => {
      const own = (await connections()).find((one) => one.id === id);
      if (!isOver) setSaid(own?.say ? `${title}: ${own.say}` : `No values from ${title} now.`);
    }, PATIENCE);
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  }, [hasSome, id, title]);
  if (hasSome) return null;
  return (
    <p className={styles.hidden} role="status">
      {said ?? `Reading ${title}…`}
    </p>
  );
}

/** Under a list of values: the sensor program that isn't the main one is read too, and so are other PCs. Their values come into the list. */
export function Others() {
  const [programs, setPrograms] = useState<readonly WireSensorProgram[]>([]);
  const [pcs, setPcs] = useState<readonly WireConnection[]>([]);
  useEffect(() => {
    let isOver = false;
    // Those that nobody asks for any more are gone from it.
    void again();
    ask("/api/sensor-programs")
      .then(async (answer) => (answer.ok ? ((await answer.json()) as WireSensorPrograms).programs : []))
      // Those of the main one can be chosen without it.
      .catch(() => [])
      .then((found) => !isOver && setPrograms(found));
    void connections().then(
      (all) => !isOver && setPcs(all.filter((one) => one.for === OTHER_PCS && one.state !== "off")),
    );
    return () => {
      isOver = true;
    };
  }, []);
  const beside = new Set(programs.filter(isBeside).map(({ address }) => whichOf(address)));
  return (
    <>
      {[...beside].map((which) => (
        <Other key={which} which={which} />
      ))}
      {pcs.map(({ id, title }) => (
        <OtherPc key={id} id={id} title={title} />
      ))}
    </>
  );
}
