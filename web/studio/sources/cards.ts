// What the user has and could have, each as one card: how it is, and when it gives nothing, the one thing that helps. Pure.
import type { WireConnection, WireConnectionKind, WireSource, WireSourceState } from "../../formats/types.ts";
import type { State } from "../../ui/dot.tsx";
import { withPlaces } from "../draw/place.ts";
import type { Known } from "../pick/connection/known.ts";

export const WORDS: Record<WireConnection["state"], string> = {
  ok: "Connected",
  waiting: "Waiting",
  off: "Off",
  key: "Enter the key again.",
  out: "Sign in.",
  wrong: "Error",
};
export const DOTS: Record<WireConnection["state"], State> = {
  ok: "ok",
  waiting: "none",
  off: "none",
  key: "warn",
  out: "warn",
  wrong: "bad",
};
const NOT_RUNNING = "Not running";
const STOPPED = "No data";
const GONE = "Currently unavailable.";
/** Where the sentence stands under it. */
const SHORT = { ...WORDS, key: "Key required", out: "Signed out" };

/** needs: the user has to do something first. quiet: it gives nothing now, and nothing has to be done about it. */
export type Group = "needs" | "connected" | "quiet" | "free";

/** What a press on it opens. */
export type Opens =
  | { is: "connection"; id: string; for: string }
  | { is: "source"; id: string }
  | { is: "new"; for: string }
  | { is: "agents" };

export interface Shown {
  id: string;
  group: Group;
  title: string;
  /** One of the icons that come with Sidegrid. */
  icon: string;
  state?: State;
  word?: string;
  about?: string;
  help?: string;
  opens: Opens;
}

/** What Sidegrid says of itself, or again of two others that stand there, and what only does something. Nothing of the user's is missing there. */
const OWN = ["app", "alerts", "services", "onair", "programs", "wallpaper", "monitors"];
/** The chat is read with the connections to Twitch and YouTube. */
const CHAT = "chat";
const AGENTS = "agents";
/** What the sensors of the PC can come from: they are chosen in a place of their own. */
export const INFOPANEL = "infopanel";
export const RUST_PANEL = "rust-panel";
const PROGRAMS = [INFOPANEL, RUST_PANEL];

const ICONS: Readonly<Record<string, string>> = {
  agents: "robot",
  audio: "volume",
  calendar: "calendar",
  chat: "chat",
  clock: "clock",
  deck: "keyboard",
  energy: "bolt",
  discord: "headset",
  spotify: "music",
  infopanel: "cpu",
  internet: "globe",
  media: "music",
  meld: "scene",
  news: "news",
  notices: "bell",
  obs: "record",
  openrgb: "light",
  ping: "network",
  "sensors-pc": "cpu",
  steam: "game",
  streamerbot: "robot",
  timer: "timer",
  twitch: "video",
  wavelink: "sliders",
  weather: "weather",
  youtube: "play",
};
const iconOf = (id: string) => (Object.hasOwn(ICONS, id) ? (ICONS[id] as string) : id.includes("/") ? "box" : "server");

/** The sources with the values of this connection, and of no other. */
export function sourceOf({ id, for: of }: WireConnection, { connections }: Known, sources: readonly WireSource[]) {
  const own = of.includes("/") ? `pkg.${of.split("/")[0]}.${id}` : `${of}.${id}`;
  const isAlone = connections.filter((one) => one.for === of).length === 1;
  return sources.find((one) => one.id === own) ?? (isAlone ? sources.find((one) => one.id === of) : undefined);
}

export const valuesIn = (count: number) => `${count} ${count === 1 ? "value" : "values"}`;

interface Asked {
  /** Without those of the sensors of the PC: they have a place of their own. */
  sources: readonly WireSource[];
  /** How many values each source has. */
  counts: ReadonlyMap<string, number>;
  states: Readonly<Record<string, WireSourceState>>;
  known: Known;
  /** The sources of programs that say of themselves that they aren't running. */
  away?: ReadonlySet<string>;
  /** Whether the coding agents are switched on. */
  agentsOn?: boolean;
}

function ofConnection(connection: WireConnection, asked: Asked): Shown {
  const { id, title, for: of, state, say, signIn, away } = connection;
  const what = asked.known.kinds.find((one) => one.for === of)?.title ?? of;
  const source = sourceOf(connection, asked.known, asked.sources);
  const count = source && state === "ok" ? asked.counts.get(source.id) : undefined;
  // The source can have stopped behind it, for all that are connected to it.
  const reader = (source ?? asked.sources.find((one) => one.id === of))?.reader;
  const behind = reader ? asked.states[reader] : undefined;
  const isStopped = state === "ok" && behind?.state === "stopped";
  const one = { id: `connection ${id}`, title, icon: iconOf(of), opens: { is: "connection", id, for: of } } as const;
  const named = what !== title ? what : undefined;
  if (state === "off") return { ...one, group: "quiet", state: "none", word: SHORT.off, about: named };
  if (away)
    return {
      ...one,
      group: "quiet",
      state: "none",
      word: NOT_RUNNING,
      about: [named, say].filter(Boolean).join(" · "),
    };
  if (isStopped)
    return { ...one, group: "needs", state: "warn", word: STOPPED, about: named, help: behind.say ?? GONE };
  const isNeeded = DOTS[state] === "warn" || DOTS[state] === "bad" || (state === "waiting" && signIn);
  return {
    ...one,
    group: isNeeded ? "needs" : "connected",
    state: DOTS[state],
    word: SHORT[state],
    about: [named, count && valuesIn(count)].filter(Boolean).join(" · ") || undefined,
    help: say ?? (isNeeded ? WORDS[state] : undefined),
  };
}

function ofSource(source: WireSource, { counts, states, away }: Asked): Shown {
  const { id, title, hidden, reader } = source;
  const state = reader ? states[reader] : undefined;
  const one = { id: `source ${id}`, title, icon: iconOf(id), opens: { is: "source", id } } as const;
  if (state?.state === "stopped")
    return {
      ...one,
      ...{ group: "needs", state: "warn", word: STOPPED },
      help: state.say ?? GONE,
    };
  if (away?.has(id)) return { ...one, group: "quiet", state: "none", word: NOT_RUNNING };
  if (state?.state === "ok") {
    const about = [valuesIn(counts.get(id) ?? 0), hidden && "hidden in the value picker"].filter(Boolean).join(" · ");
    return { ...one, group: "connected", state: "ok", word: "Available", about, help: state.note };
  }
  if (reader) return { ...one, group: "connected", state: "none", word: "Waiting" };
  return { ...one, group: "quiet", state: "none", word: "Unavailable", about: "No local reader available" };
}

const ofKind = ({ for: of, title }: WireConnectionKind): Shown => ({
  id: `new ${of}`,
  group: "free",
  title,
  icon: iconOf(of),
  opens: { is: "new", for: of },
});

/** `isApart`: the sensors are chosen in their own place, so what they can come from is there. */
export function cardsOf(asked: Asked, isApart: boolean): Shown[] {
  const { sources, known, agentsOn } = asked;
  const isHere = (of: string) => !isApart || !PROGRAMS.includes(of);
  const own = known.connections.filter((one) => isHere(one.for));
  // What a connection brings is on its card.
  const brought = new Set<string | undefined>([
    ...[CHAT, ...known.kinds.map((kind) => kind.for)],
    ...known.connections.flatMap((one) => [one.for, sourceOf(one, known, sources)?.id]),
  ]);
  const isBrought = ({ id }: WireSource) => brought.has(id) || withPlaces(id);
  const alone = sources.filter((one) => ![...OWN, ...PROGRAMS].includes(one.id) && !isBrought(one));
  const free = known.kinds.filter((kind) => isHere(kind.for) && !own.some((one) => one.for === kind.for));
  const agents = alone.find((one) => one.id === AGENTS && agentsOn === false);
  const all = [
    ...own.map((one) => ofConnection(one, asked)),
    ...alone.filter((one) => one !== agents).map((one) => ofSource(one, asked)),
    ...free.map(ofKind),
  ];
  if (agents) all.push({ ...ofKind({ for: AGENTS, title: agents.title, fields: [] }), opens: { is: "agents" } });
  // What is wrong comes first, and what gives nothing comes last.
  const rank = ({ state }: Shown) => ["bad", "warn", "ok", "none"].indexOf(state ?? "none");
  return all.sort((a, b) => rank(a) - rank(b));
}
