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
/** Where the sentence stands under it. */
const SHORT = { ...WORDS, key: "Needs its key", out: "Signed out" };

/** needs: the user has to do something first. */
export type Group = "needs" | "connected" | "free";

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
  isFlat?: boolean;
  opens: Opens;
}

/** What Sidegrid says of itself, or again of two others that stand there, and what only does something. Nothing of the user's is missing there. */
const OWN = ["app", "alerts", "services", "onair", "programs"];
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
  infopanel: "cpu",
  media: "music",
  meld: "scene",
  notices: "bell",
  obs: "record",
  ping: "network",
  steam: "game",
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
  /** Whether the coding agents are switched on. */
  agentsOn?: boolean;
}

function ofConnection(connection: WireConnection, asked: Asked): Shown {
  const { id, title, for: of, state, say, signIn } = connection;
  const kind = asked.known.kinds.find((one) => one.for === of);
  const source = sourceOf(connection, asked.known, asked.sources);
  const count = source && state === "ok" ? asked.counts.get(source.id) : undefined;
  const isNeeded = DOTS[state] === "warn" || DOTS[state] === "bad" || (state === "waiting" && signIn);
  const what = kind?.title ?? of;
  return {
    id: `connection ${id}`,
    group: isNeeded ? "needs" : "connected",
    title,
    icon: iconOf(of),
    state: DOTS[state],
    word: SHORT[state],
    about: [what !== title && what, count && valuesIn(count)].filter(Boolean).join(" · ") || undefined,
    help: say ?? (isNeeded ? WORDS[state] : undefined),
    isFlat: state === "off",
    opens: { is: "connection", id, for: of },
  };
}

function ofSource(source: WireSource, { counts, states }: Asked): Shown {
  const { id, title, hidden, reader } = source;
  const state = reader ? states[reader] : undefined;
  const one = { id: `source ${id}`, title, icon: iconOf(id), opens: { is: "source", id } } as const;
  if (state?.state === "stopped")
    return {
      ...one,
      ...{ group: "needs", state: "warn", word: "Gives nothing" },
      help: state.say ?? "It isn't there now.",
    };
  if (state?.state === "ok") {
    const about = [valuesIn(counts.get(id) ?? 0), hidden && "hidden where one is chosen"].filter(Boolean).join(" · ");
    return { ...one, group: "connected", state: "ok", word: "Works", about, help: state.note };
  }
  return {
    ...one,
    ...{ group: "connected", state: "none", isFlat: true },
    ...(reader ? { word: "Waiting" } : { word: "Not here", about: "Nothing reads it on this PC" }),
  };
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
  const alone = sources.filter((one) => !OWN.includes(one.id) && !isBrought(one));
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
