// Which program the sensors of the PC come from, and how each of the two is doing.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  Settings,
  WireConnection,
  WireRustPanel,
  WireSensorProgram,
  WireSensorPrograms,
} from "../../../formats/types.ts";
import { useAround } from "../../draw/around.ts";
import type { Doc } from "../../files/document.ts";
import { addressIn, INFOPANEL, RUST_PANEL, short, withAddress } from "../../files/sensor-address.ts";
import { useFile } from "../../files/use.ts";
import { useEvery } from "../../frame/every.ts";
import { say } from "../../frame/messages.tsx";
import { ask } from "../../server.ts";
import { isFar, type Known, TITLES, usedIn, type Which, whichOf } from "./how.ts";
import { SENSORS, useStates } from "./states.ts";

/** Where one is read when it is chosen: where Rust Panel was the last time, or else on this PC. A program that answers as Rust Panel and is another one is taken as it was found. */
export function addressFor(which: Which, programs: readonly WireSensorProgram[] = [], kept?: string): string {
  if (which === "infopanel") return INFOPANEL;
  if (kept) return kept;
  const found = programs.find((one) => one.answers && whichOf(one.address) === which);
  return found?.title && !found.title.startsWith(TITLES[which]) ? found.address : RUST_PANEL;
}

/** What is kept of Rust Panel at another address: that, and whether it gave a key. Undefined: nobody has said yet. Asked again whenever `when` is another one. */
export function useKept(when?: string): WireRustPanel | undefined {
  const [kept, setKept] = useState<WireRustPanel>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is asked again for each.
  useEffect(() => {
    let isOver = false;
    const none = { paired: false };
    ask("/api/rust-panel")
      .then(async (answer) => (answer.ok ? ((await answer.json()) as WireRustPanel) : none))
      .catch(() => none)
      .then((now) => !isOver && setKept(now));
    return () => {
      isOver = true;
    };
  }, [when]);
  return kept;
}

/** Said only once it is so: what isn't saved stays as it was, and why is said beside it. */
export async function choose(file: Doc<Settings>, address: string | undefined, kept?: WireRustPanel) {
  const before = addressIn(file.state().doc);
  file.change((doc) => withAddress(doc, address));
  if (!(await file.flush())) return;
  say(saidOf(address, before, kept));
}

/** What is said once it is saved. An address that goes is named: it is typed again when that one is to be read again. */
export function saidOf(address: string | undefined, before: string | undefined, kept?: WireRustPanel): string {
  const from = address && (isFar(address) ? short(address) : TITLES[whichOf(address)]);
  const now = from ? `Sensor source changed to ${from}.` : "Automatic sensor detection enabled.";
  // The server forgets a key once Rust Panel is somewhere else.
  const isThere = (at: string) => kept?.address && new URL(at).origin === new URL(kept.address).origin;
  const isOver = kept?.paired && address && address !== INFOPANEL && !isThere(address);
  if (isOver && kept.address)
    return `${now} The key for ${short(kept.address)} is forgotten. You can take this PC back in Rust Panel there.`;
  return before && before !== address && isFar(before) ? `${now} The address before was ${short(before)}.` : now;
}

const EVERY = 10_000;

/** The programs that answer now, asked again whenever `when` is another one. `of`: what was chosen when they were asked for. */
function usePrograms(when: string, of: string | undefined) {
  const [found, setFound] = useState<{ of?: string; programs: WireSensorProgram[] }>();
  const last = useRef(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is asked again for each.
  const look = useCallback(async () => {
    last.current += 1;
    const own = last.current;
    try {
      const answer = await ask("/api/sensor-programs");
      if (!answer.ok) return;
      const { programs } = (await answer.json()) as WireSensorPrograms;
      // An older answer can come after a newer one.
      if (own === last.current) setFound({ of, programs });
    } catch {
      // How the source is doing is known without it.
    }
  }, [when, of]);
  useEvery(EVERY, look);
  return found;
}

/** What was chosen, and what is known of both. */
export function usePick(infopanel: WireConnection | undefined, count?: number) {
  const { file, ...settings } = useFile("settings");
  const state = useStates()[SENSORS];
  const chosen = addressIn(settings.doc);
  const found = usePrograms(`${state?.state} ${state?.code} ${infopanel?.id} ${infopanel?.state}`, chosen);
  const programs = found?.programs;
  const kept = useKept(`${chosen} ${state?.state}`);
  const screens = useAround()?.screens;
  const used = useMemo(() => screens && usedIn(screens), [screens]);
  const known: Known = { chosen, programs, state, infopanel, count, kept, used };
  const main = programs?.find((one) => one.main);
  /** The one to switch to: what was chosen doesn't answer, and this does. */
  const instead =
    chosen && found?.of === chosen && state?.state === "stopped" && main && !main.answers
      ? programs?.find((one) => one.answers)
      : undefined;
  return { file, settings, chosen, state, known, main, instead };
}
