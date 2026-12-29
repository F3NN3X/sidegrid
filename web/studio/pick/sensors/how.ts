// How each of the two sensor programs is doing, in words. Pure.
import type {
  Screen,
  WireConnection,
  WireRustPanel,
  WireSensorProgram,
  WireSourceState,
} from "../../../formats/types.ts";
import type { State } from "../../../ui/dot.tsx";
import type { Named } from "../../draw/around.ts";
import { INFOPANEL, RUST_PANEL, short } from "../../files/sensor-address.ts";
import { OWN } from "./own.ts";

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

/** Whether one can be read beside the main one, by its own name. A test build of InfoPanel can be where Rust Panel is, and is none. */
export const isBeside = ({ main, answers, address, title }: WireSensorProgram) =>
  !main && answers && (whichOf(address) === "infopanel" || (title?.startsWith(TITLES["rust-panel"]) ?? true));

/** How many values of each program the screens have by its own name. */
export function usedIn(screens: Named<Screen>): Record<Which, number> {
  const all = JSON.stringify([...screens.values()].map(({ doc }) => doc));
  const of = (which: Which) => new Set(all.match(new RegExp(`${OWN[which]}\\.[\\w-]+\\.[\\w-]+`, "g"))).size;
  return { "rust-panel": of("rust-panel"), infopanel: of("infopanel") };
}

export interface How {
  state: State;
  words: string;
}

export interface Known {
  chosen?: string;
  programs?: readonly WireSensorProgram[];
  state?: WireSourceState;
  /** What is saved for InfoPanel 2. */
  infopanel?: WireConnection;
  /** How many readings there are, where that is known. */
  count?: number;
  /** What is kept of Rust Panel at another address. */
  kept?: WireRustPanel;
  /** How many of its values the screens have by its own name. */
  used?: Readonly<Record<Which, number>>;
}

/** Which one is read, or is to be. Undefined: nobody chose, and none is found. */
export function readOf({ chosen, programs, state }: Known): Which | undefined {
  if (chosen) return whichOf(chosen);
  const main = state?.state === "ok" && programs?.find((one) => one.main);
  return main ? whichOf(main.address) : undefined;
}

/** How one of them is doing, in words. */
export function howIs(which: Which, known: Known): How {
  const { chosen, programs, state, infopanel, count, kept, used } = known;
  const isRead = readOf(known) === which;
  const own = programs?.filter(({ address }) => whichOf(address) === which);
  const program = own?.find((one) => one.main) ?? own?.find((one) => one.answers);
  const title = program?.title ?? TITLES[which];
  // The main one says all of that itself.
  const uses = isRead ? 0 : (used?.[which] ?? 0);
  const values = `${uses} ${uses === 1 ? "value" : "values"}`;
  const empty = uses > 0 ? ` ${values} ${uses === 1 ? "is" : "are"} empty.` : "";
  if (which === "infopanel") {
    const bad = isRead ? "bad" : "none";
    if (!infopanel) return { state: bad, words: `Disconnected.${empty}` };
    if (infopanel.state === "off") return { state: bad, words: `Disabled.${empty}` };
    if (infopanel.state === "key")
      return { state: "warn", words: `${infopanel.say ?? "Enter the link again."}${empty}` };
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
  if (isRead && !isGone) return { state: "none", words: "Searching…" };
  if (program && isBeside(program))
    return uses > 0
      ? { state: "ok", words: `Also read: ${values} on your screens.` }
      : { state: "none", words: "Running. You can choose its values for a card." };
  if (!isRead && program?.answers) return { state: "none", words: `${title} is running but isn't the active source.` };
  if (programs && uses > 0) return { state: "warn", words: `Not running.${empty}` };
  if (which === "rust-panel" && !isRead && kept?.address)
    return { state: "none", words: `Found at ${short(kept.address)}, but isn't the active source.` };
  if (!programs) return { state: "none", words: "Searching…" };
  if (which === "infopanel" && infopanel?.state === "wrong" && infopanel.say)
    return { state: "bad", words: infopanel.say };
  const words =
    which === "infopanel" ? "Connected but not responding." : "Start the app on this PC and enable its Data API.";
  return { state: isRead ? "bad" : "none", words };
}
