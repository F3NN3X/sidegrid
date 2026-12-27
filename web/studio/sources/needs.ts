// What each source gives now, and when it gives nothing, the one thing that helps. Pure.
import type { WireConnection, WireConnectionKind, WireSourceState, WireValueList } from "../../formats/types.ts";
import type { State } from "../../ui/dot.tsx";
import { withPlaces } from "../draw/place.ts";
import type { Known } from "../pick/connection/known.ts";
import { SENSORS } from "../pick/sensors/states.ts";

type Source = WireValueList["sources"][number];

export const WORDS: Record<WireConnection["state"], string> = {
  ok: "Connected",
  waiting: "Waiting",
  off: "Off",
  key: "Enter the key again.",
  out: "Sign in.",
  wrong: "Doesn't work",
};
export const DOTS: Record<WireConnection["state"], State> = {
  ok: "ok",
  waiting: "none",
  off: "none",
  key: "warn",
  out: "warn",
  wrong: "bad",
};

/** Where in this section something can be done about it. */
export type Way = [title: string, ...to: string[]];

export interface Need {
  id: string;
  title: string;
  state: State;
  words: string;
  way?: Way;
}

/** What Sidegrid says of itself, or again of two others that stand there, and what only does something. Nothing of the user's is missing there. */
const OWN = ["app", "alerts", "services", "onair", "programs"];
/** What the chat is read with. */
const CHATS = ["twitch", "youtube"];

/** The connections that a source reads. One of a plugin is a source by itself. */
function readBy(source: string, connections: WireConnection[]): WireConnection[] {
  if (source === "chat") return connections.filter((one) => CHATS.includes(one.for));
  const isIt = (one: WireConnection) => `pkg.${one.for.split("/")[0]}.${one.id}` === source;
  return connections.filter((one) => (one.for.includes("/") ? isIt(one) : one.for === source));
}

/** Undefined: it gives values. */
function needOf(
  source: Source,
  state: WireSourceState | undefined,
  connections: WireConnection[],
  agentsOn: boolean | undefined,
): Omit<Need, "id" | "title"> | undefined {
  const own = readBy(source.id, connections);
  if (own.length > 0 && !own.some((one) => one.state === "ok")) {
    const one = own.find((one) => DOTS[one.state] !== "none") ?? (own[0] as WireConnection);
    const words = one.say ?? (one.state === "off" ? "It is turned off." : WORDS[one.state]);
    return { state: DOTS[one.state], words, way: ["Open", "connections", "open", one.id] };
  }
  if (!source.reader) return { state: "none", words: "Nothing reads it on this PC." };
  if (source.id === "agents" && agentsOn === false)
    return { state: "none", words: "Claude Code and Codex aren't switched on here.", way: ["Set up", "agents"] };
  if (state?.state === "ok") return undefined;
  if (state?.state === "stopped") return { state: "warn", words: state.say ?? "It isn't there now." };
  return { state: "none", words: "Waiting for what it says first." };
}

export interface Overview {
  gives: Source[];
  needs: Need[];
  /** What nothing is connected to yet. */
  free: WireConnectionKind[];
}

/** The sensors of the PC are apart from this: they have a place of their own. */
export function overviewOf(
  sources: readonly Source[],
  states: Readonly<Record<string, WireSourceState>>,
  { connections, kinds }: Known,
  agentsOn: boolean | undefined,
): Overview {
  const isFree = (of: string) => !connections.some((one) => one.for === of);
  const free = kinds.filter((kind) => isFree(kind.for));
  const isWaiting = ({ id }: Source) =>
    id === "chat" ? CHATS.every(isFree) : free.some((kind) => kind.for === id && !kind.for.includes("/"));
  // A place of the weather is no more than the weather: its connection says how it is doing.
  const shown = sources.filter(
    (one) => !OWN.includes(one.id) && one.reader !== SENSORS && !withPlaces(one.id) && !isWaiting(one),
  );
  const all = shown.map((source) => ({
    source,
    need: needOf(source, states[source.reader ?? ""], connections, agentsOn),
  }));
  // First what is wrong, and then what something can be done about.
  const rank = ({ state, way }: Omit<Need, "id" | "title">) => (state === "none" ? 2 : 0) + (way ? 0 : 1);
  return {
    gives: all.flatMap(({ source, need }) => (need ? [] : [source])),
    needs: all
      .flatMap(({ source: { id, title }, need }) => (need ? [{ id, title, ...need }] : []))
      .sort((a, b) => rank(a) - rank(b)),
    free,
  };
}
