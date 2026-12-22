// The server went to another port while this page is open, and the page goes there too. For the browser that is another place, where nothing
// is kept yet: how the studio is laid out, and what isn't saved. So the page takes it along, in the name of its window, which stays.
import type { WireLiveMoved } from "../formats/types.ts";
import { inApp } from "./frame/app.ts";
import { askOnlyWhile } from "./server.ts";

/** What each window takes along. The first that comes there puts all of it in, and the others only what they themselves didn't get saved. */
interface Luggage {
  /** One for all windows of a move. */
  id: string;
  from: string;
  kept: [string, string][];
  own: string[];
}
const [MOVE, ARRIVED] = ["move", "arrived"];
/** What isn't saved within that time is taken along. The server keeps the port before for ten seconds, and saves there what comes. */
const SAVES = 500;
/** A page that is still here after that didn't get there, and tries it again. */
const STAYS = 5000;
/** How often it is looked whether what was typed is saved by now, or can't be any more. */
const LOOKS = 1000;
/** How long the port here has to say whether it is still the server's. */
const ANSWERS = 2000;
/** As long as the server keeps the port before. After that nothing is sent there, whatever it answers. */
const KEEPS = 10_000;
/** Windows that come so soon after each other went together, also when the server went on to yet another port meanwhile. */
const TOGETHER = 60_000;

function unpack() {
  const text = window.name;
  // Only a window of the app takes any: in a browser another page can have given it that name.
  if (!inApp || !text.startsWith(`${MOVE} `)) return;
  window.name = "";
  try {
    const { id, from, kept, own } = JSON.parse(text.slice(MOVE.length)) as Luggage;
    if (from === location.origin) return;
    const [last, at] = (localStorage.getItem(ARRIVED) ?? "").split(" ");
    const isFirst = last !== id && !(Date.now() - Number(at ?? 0) < TOGETHER);
    if (isFirst) {
      localStorage.clear();
      localStorage.setItem(ARRIVED, `${id} ${Date.now()}`);
    }
    for (const [name, value] of kept) if (isFirst || own.includes(name)) localStorage.setItem(name, value);
  } catch {
    // It is only not remembered.
  }
}

function pack() {
  try {
    const id = localStorage.getItem(MOVE) ?? crypto.randomUUID();
    localStorage.setItem(MOVE, id);
    const kept = Object.entries(localStorage).filter(([name]) => name !== MOVE && name !== ARRIVED);
    const own = kept.map(([name]) => name).filter((name) => unsaved?.isOwn(name));
    window.name = `${MOVE} ${JSON.stringify({ id, from: location.origin, kept, own } satisfies Luggage)}`;
  } catch {
    // The same.
  }
}

interface Unsaved {
  save: () => Promise<unknown>;
  /** Whether what the browser keeps by this name is what this window didn't get saved. */
  isOwn: (name: string) => boolean;
}
let unsaved: Unsaved | undefined;
/** Saves before the page goes, and says what goes along when that can't be done. */
export const beforeMoving = (how: Unsaved) => {
  unsaved = how;
};

/** `kept`: the port here still takes what is saved. `over`: it isn't the server's any more. */
type Time = "kept" | "over";

interface Typed {
  isThere: () => boolean;
  /** Whether the user can be asked now: not while something else is. */
  canAsk: () => boolean;
  /** Asks whether the page can go. `lost`: the question went away without an answer. Gives how it is taken back. */
  ask: (time: Time, go: () => void, lost: () => void) => () => void;
}
let typed: Typed | undefined;
/** What is typed in a form and would be gone. */
export const askBeforeMoving = (how: Typed) => {
  typed = how;
};

/** Where the server is, when that isn't here, and when this page heard so first. */
let to: number | undefined;
let since = 0;
let is: "here" | "asking" | "going" = "here";

function next() {
  is = "here";
  if (to === undefined) return;
  if (typed?.isThere()) void wait(typed);
  else void go();
}

/** Whether the server still has the port here: it says then that it is somewhere else (`elsewhere` in http/mod.rs). */
async function timeNow(): Promise<Time> {
  if (Date.now() - since > KEEPS) return "over";
  try {
    const answer = await fetch("/api/status", { signal: AbortSignal.timeout(ANSWERS) });
    return answer.status === 421 ? "kept" : "over";
  } catch {
    return "over";
  }
}

/**
 * The page goes when what is typed is saved, or gone. The user is asked, and asked again when the time to save it is over, or when the
 * question went away without an answer.
 */
async function wait({ isThere, canAsk, ask }: Typed) {
  is = "asking";
  let told: Time | undefined;
  let takeBack = () => {};
  while (to !== undefined && isThere()) {
    const time = await timeNow();
    if (is !== "asking") return;
    if (time !== told && canAsk()) {
      told = time;
      const lost = () => {
        if (told === time) told = undefined;
      };
      takeBack = ask(time, () => void go(), lost);
    }
    await new Promise((done) => setTimeout(done, LOOKS));
    if (is !== "asking") return;
  }
  takeBack();
  next();
}

async function go() {
  is = "going";
  await Promise.race([unsaved?.save(), new Promise((done) => setTimeout(done, SAVES))]).catch(() => {});
  if (to !== undefined) {
    if (inApp) pack();
    const place = new URL(location.href);
    place.port = String(to);
    location.replace(place);
  }
  setTimeout(next, STAYS);
}

/** The server says it to everybody who is connected, and the app to its windows. A page that vite serves is somewhere else, and stays there. */
export function moved({ to: port }: Pick<WireLiveMoved, "to">) {
  const before = to;
  to = import.meta.env.DEV || port === Number(location.port) ? undefined : port;
  if (to !== undefined && before === undefined) since = Date.now();
  // What is sent has the token in it, and a form can have a password.
  askOnlyWhile(to === undefined ? undefined : async () => (await timeNow()) === "kept");
  if (is === "here") next();
}

unpack();
// The app says it too, as a page can have missed it.
window.addEventListener("sidegrid-moved", (event) => {
  event.preventDefault();
  moved({ to: (event as CustomEvent<number>).detail });
});
// Only a page at the server's own port is given a token: the server can have come back to this one.
window.addEventListener("sidegrid-token", () => moved({ to: Number(location.port) }));
