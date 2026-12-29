import { useEffect, useState } from "react";
import type { WireSensorProgram, WireSensorPrograms } from "../../../formats/types.ts";
import { useKnown, wonder } from "../../draw/around.ts";
import { theLive } from "../../live.ts";
import { ask } from "../../server.ts";
import { isBeside, TITLES, type Which, whichOf } from "../sensors/how.ts";
import { OWN } from "../sensors/own.ts";
import { useStates } from "../sensors/states.ts";
import styles from "./hidden.module.css";

/** Its values are read for as long as this is there, so that they can be chosen. */
function Other({ which }: { which: Which }) {
  const source = OWN[which];
  const known = useKnown();
  const state = useStates()[source];
  useEffect(() => theLive().listen(`${source}.*`, wonder), [source]);
  if (known?.some((value) => value.source === source)) return null;
  return (
    <p className={styles.hidden} role="status">
      {state?.state === "stopped" ? state.say : `Reading ${TITLES[which]}…`}
    </p>
  );
}

/** Under a list of values: the sensor program that isn't the main one is read too, and its values come into the list. */
export function Others() {
  const [programs, setPrograms] = useState<readonly WireSensorProgram[]>([]);
  useEffect(() => {
    let isOver = false;
    ask("/api/sensor-programs")
      .then(async (answer) => (answer.ok ? ((await answer.json()) as WireSensorPrograms).programs : []))
      // Those of the main one can be chosen without it.
      .catch(() => [])
      .then((found) => !isOver && setPrograms(found));
    return () => {
      isOver = true;
    };
  }, []);
  return [...new Set(programs.filter(isBeside).map(({ address }) => whichOf(address)))].map((which) => (
    <Other key={which} which={which} />
  ));
}
