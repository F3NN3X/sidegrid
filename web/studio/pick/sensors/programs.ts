// Which program the sensors of the PC come from, and how each of the two is doing.
import { useCallback, useEffect, useRef, useState } from "react";
import type {
  Settings,
  WireConnection,
  WireRustPanel,
  WireSensorProgram,
  WireSensorPrograms,
  WireSourceState,
} from "../../../formats/types.ts";
import type { State } from "../../../ui/dot.tsx";
import type { Doc } from "../../files/document.ts";
import { addressIn, INFOPANEL, RUST_PANEL, short, withAddress } from "../../files/sensor-address.ts";
import { useFile } from "../../files/use.ts";
import { useEvery } from "../../frame/every.ts";
import { say } from "../../frame/messages.tsx";
import { ask } from "../../server.ts";
import { SENSORS, useStates } from "./states.ts";

export type Which = "rust-panel" | "infopanel";
export const TITLES: Readonly<Record<Which, string>> = { "rust-panel": "Rust Panel", infopanel: "InfoPanel 2" };
export const whichOf = (address: string): Which => (address === INFOPANEL ? "infopanel" : "rust-panel");

/** What is in the settings when one of them on this PC is chosen. */
const CHOICES: Readonly<Record<Which, string>> = { "rust-panel": RUST_PANEL, infopanel: INFOPANEL };
/** Rust Panel on another PC, or at another port of this one. */
export const isFar = (address: string | undefined) =>
  address !== undefined && !Object.values(CHOICES).includes(address);

/** What a source stops with when Rust Panel on another PC wants a code. */
export const PAIR = "pair";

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
  const now = from ? `The sensors come from ${from} now.` : "Sidegrid finds the sensors by itself now.";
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

export interface How {
  state: State;
  words: string;
}

interface Known {
  chosen?: string;
  programs?: readonly WireSensorProgram[];
  state?: WireSourceState;
  /** What is saved for InfoPanel 2. */
  infopanel?: WireConnection;
  /** How many readings there are, where that is known. */
  count?: number;
  /** What is kept of Rust Panel at another address. */
  kept?: WireRustPanel;
}

/** Which one is read, or is to be. Undefined: nobody chose, and none is found. */
export function readOf({ chosen, programs, state }: Known): Which | undefined {
  if (chosen) return whichOf(chosen);
  const main = state?.state === "ok" && programs?.find((one) => one.main);
  return main ? whichOf(main.address) : undefined;
}

/** How one of them is doing, in words. */
export function howIs(which: Which, known: Known): How {
  const { chosen, programs, state, infopanel, count, kept } = known;
  const isRead = readOf(known) === which;
  const own = programs?.filter(({ address }) => whichOf(address) === which);
  const program = own?.find((one) => one.main) ?? own?.find((one) => one.answers);
  const title = program?.title ?? TITLES[which];
  if (which === "infopanel") {
    const bad = isRead ? "bad" : "none";
    if (!infopanel) return { state: bad, words: "Isn't connected." };
    if (infopanel.state === "off") return { state: bad, words: "Is turned off." };
    if (infopanel.state === "key") return { state: "warn", words: infopanel.say ?? "Enter the link again." };
  }
  const far = isRead && chosen && isFar(chosen) ? short(chosen) : undefined;
  if (isRead && state?.state === "ok") {
    const readings =
      count === undefined ? "the sensors of this PC" : `${count} ${count === 1 ? "reading" : "readings"}`;
    const from = far ? `, from ${far}` : "";
    return { state: "ok", words: `${title} gives ${readings}${from}.${state.note ? ` ${state.note}` : ""}` };
  }
  const isGone = which === "rust-panel" && !far && ["not-found", "gone"].includes(state?.code ?? "");
  if (isRead && state?.state === "stopped" && !isGone)
    return {
      state: state.code === PAIR ? "warn" : "bad",
      words: `${state.say}${far ? ` The address is ${far}.` : ""}`,
    };
  if (isRead && !isGone) return { state: "none", words: "Looking for it…" };
  if (!isRead && program?.answers) return { state: "none", words: `${title} runs, and isn't read.` };
  if (which === "rust-panel" && !isRead && kept?.address)
    return { state: "none", words: `Is at ${short(kept.address)}, and isn't read.` };
  if (!programs) return { state: "none", words: "Looking for it…" };
  if (which === "infopanel" && infopanel?.state === "wrong" && infopanel.say)
    return { state: "bad", words: infopanel.say };
  const words =
    which === "infopanel"
      ? "Is connected, and doesn't answer now."
      : "Isn't running on this PC, or its Data API is off.";
  return { state: isRead ? "bad" : "none", words };
}

/** What was chosen, and what is known of both. */
export function usePick(infopanel: WireConnection | undefined, count?: number) {
  const { file, ...settings } = useFile("settings");
  const state = useStates()[SENSORS];
  const chosen = addressIn(settings.doc);
  const found = usePrograms(`${state?.state} ${state?.code} ${infopanel?.id} ${infopanel?.state}`, chosen);
  const programs = found?.programs;
  const kept = useKept(`${chosen} ${state?.state}`);
  const known: Known = { chosen, programs, state, infopanel, count, kept };
  const main = programs?.find((one) => one.main);
  /** The one to switch to: what was chosen doesn't answer, and this does. */
  const instead =
    chosen && found?.of === chosen && state?.state === "stopped" && main && !main.answers
      ? programs?.find((one) => one.answers)
      : undefined;
  return { file, settings, chosen, state, known, main, instead };
}
