// How each of the two sensor programs is doing, in words. Pure.
import type { WireConnection, WireRustPanel, WireSensorProgram, WireSourceState } from "../../../formats/types.ts";
import type { State } from "../../../ui/dot.tsx";
import { INFOPANEL, RUST_PANEL, short } from "../../files/sensor-address.ts";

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

/** A test build of InfoPanel can be where Rust Panel is, and is none. One that says nothing is one. */
const isRustPanel = (title: string | undefined) => title?.startsWith(TITLES["rust-panel"]) ?? true;

/** Whether one can be read beside the main one, by its own name. */
export const isBeside = ({ main, answers, address, title }: WireSensorProgram) =>
  !main && answers && (whichOf(address) === "infopanel" || isRustPanel(title));

/** Whether this address is one of this PC. */
const isHere = (address: string) =>
  URL.canParse(address) && /^(localhost|127\.[\d.]+|\[::1\])$/.test(new URL(address).hostname);

/** What there is of its values by its own name, in words. Empty: none is used. */
function inUse(count: number, is: (one: boolean) => string): string {
  return count > 0 ? `${count} ${count === 1 ? "value" : "values"} ${is(count === 1)}` : "";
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
  /** How many of its values are used by its own name, on a screen or anywhere else. */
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
  // Rust Panel on another PC, and a test build of InfoPanel, are the main one without being this PC's Rust Panel.
  const at = program?.main ? program.address : chosen;
  const isOther = which === "rust-panel" && at !== undefined && !(isHere(at) && isRustPanel(program?.title));
  const uses = isRead && !isOther ? 0 : (used?.[which] ?? 0);
  const values = inUse(uses, (one) => (one ? "from it is in use." : "from it are in use."));
  const empty = inUse(uses, (one) => (one ? "in use is empty." : "in use are empty."));
  const lacks = empty && ` ${empty}`;
  if (which === "infopanel") {
    const bad = isRead ? "bad" : "none";
    if (!infopanel) return { state: bad, words: `Disconnected.${lacks}` };
    if (infopanel.state === "off") return { state: bad, words: `Disabled.${lacks}` };
    if (infopanel.state === "key")
      return { state: "warn", words: `${infopanel.say ?? "Enter the link again."}${lacks}` };
  }
  const far = isRead && chosen && isFar(chosen) ? short(chosen) : undefined;
  // The one of this PC beside the main one of the same name.
  const isThere = own?.some(isBeside);
  const beside =
    isRead && uses > 0 ? ` From Rust Panel on this PC: ${isThere ? inUse(uses, () => "in use.") : empty}` : "";
  if (isRead && state?.state === "ok") {
    const readings =
      count === undefined ? "the sensors of this PC" : `${count} ${count === 1 ? "reading" : "readings"}`;
    const from = far ? `, from ${far}` : "";
    return { state: "ok", words: `${title} gives ${readings}${from}.${state.note ? ` ${state.note}` : ""}${beside}` };
  }
  const isGone = which === "rust-panel" && !far && ["not-found", "gone"].includes(state?.code ?? "");
  if (isRead && state?.state === "stopped" && !isGone)
    return {
      state: state.code === PAIR ? "warn" : "bad",
      words: `${state.say}${far ? ` The address is ${far}.` : ""}${beside}`,
    };
  if (isRead && !isGone) return { state: "none", words: "Searching…" };
  if (program && isBeside(program))
    return values
      ? { state: "ok", words: `Also read: ${values}` }
      : { state: "none", words: "Running. You can choose its values for a card." };
  // It is there, and something else is wrong, such as its key.
  if (which === "infopanel" && infopanel?.state === "wrong" && !infopanel.away && infopanel.say)
    return { state: "bad", words: `${infopanel.say}${lacks}` };
  if (!isRead && program?.answers) return { state: "none", words: `${title} is running but isn't the active source.` };
  if (programs && uses > 0) return { state: "warn", words: `Not running.${lacks}` };
  if (which === "rust-panel" && !isRead && kept?.address)
    return { state: "none", words: `Found at ${short(kept.address)}, but isn't the active source.` };
  if (!programs) return { state: "none", words: "Searching…" };
  if (which === "infopanel" && infopanel?.state === "wrong" && infopanel.say)
    return { state: "bad", words: infopanel.say };
  const words =
    which === "infopanel" ? "Connected but not responding." : "Start the app on this PC and enable its Data API.";
  return { state: isRead ? "bad" : "none", words };
}
