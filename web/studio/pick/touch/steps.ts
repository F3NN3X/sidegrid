// The set-up of a display's touch, step by step: where it stands, what a touch or another list of touchscreens makes of that, and what the
// display shows meanwhile. No React and no server.
import { howIs } from "../../../engine/actions/touchscreen.ts";
import type { TouchPanel, WireShowsSetup, WireTouchSetupNow, WireTouchscreens } from "../../../formats/types.ts";
import { isNear, isSame, layOf, offBy, type Place, pointsOf } from "./lay.ts";

export type Touchscreen = WireTouchscreens["touchscreens"][number];
export type Touch = WireTouchSetupNow["touches"][number];
export type Step = "windows" | "which" | "driver" | "circles" | "points" | "try" | "done";
export const STEPS: { step: Step; title: string }[] = [
  { step: "windows", title: "Does it work already?" },
  { step: "which", title: "Which touchscreen" },
  { step: "driver", title: "Its driver" },
  { step: "circles", title: "Touch two circles" },
  { step: "points", title: "Touch four circles" },
  { step: "try", title: "Try it" },
];

export interface Now {
  step: Step;
  /** The touchscreens it can be, by where they are plugged in. With several, all are read until one is touched: the one at `at`. */
  ports: string[];
  at: number;
  /** What is known of it. */
  panel?: TouchPanel;
  /** How far the four touches were from fitting each other, in px. */
  off?: number;
  /** What was touched at this step. */
  took: Place[];
  /** Why the last touch didn't count. */
  said?: string;
  /** Windows handles it, so there is nothing to set up. */
  isWindows?: boolean;
  /** Where the one is that was set up before: what is known of that stays until all of it is done again. */
  before?: string;
  /** Where the one is that another display has and that is taken over. That one keeps it until the last step is done. */
  over?: string;
  /** Every touchscreen that there was since this began, and that no other display has. */
  seen: Touchscreen[];
  /** Those that got the driver by mistake: another one was meant. */
  wrong: Touchscreen[];
  /** The user wants to say which one it is, also when there is only one. */
  isAsked?: boolean;
  /** Those that had the driver when it was asked for. One more that isn't the right one got it by mistake. */
  were?: Touchscreen[];
}

const CIRCLES: Place[] = [
  [0.15, 0.2],
  [0.85, 0.2],
];
const POINTS: Place[] = [
  [0.1, 0.1],
  [0.9, 0.1],
  [0.9, 0.9],
  [0.1, 0.9],
];
const MIDDLE: Place = [0.5, 0.6];
const BUTTON: Place = [0.35, 0.62];

/** What goes along from one step to the next, whichever that is. */
type Along = Partial<Pick<Now, "before" | "over" | "seen" | "wrong">>;
const start = (step: Step, { before, over, seen = [], wrong = [] }: Along, more: Partial<Now> = {}): Now => ({
  ...{ step, ports: [], at: 0, took: [], seen, wrong },
  ...(before !== undefined && { before }),
  // Asked which one it is, it can be any again.
  ...(over !== undefined && step !== "windows" && step !== "which" && { over }),
  ...more,
});
const circles = (ports: string[], along: Along) => start("circles", along, { ports });
/** Whether any of several is still the one that is meant. */
export const isAny = ({ step, ports, took }: Now) => step === "circles" && ports.length > 1 && took.length === 0;
const hasDriver = ({ ready, part }: Touchscreen) => ready || part === true;
const driver = (port: string, free: readonly Touchscreen[], along: Along) =>
  start("driver", along, { ports: [port], were: free.filter(hasDriver) });
const portsOf = (all: readonly Touchscreen[]) => all.map((one) => one.port);
/** Whether it is among these. Another one in the same socket isn't. */
const isIn = (all: readonly Touchscreen[], { port, usb }: Touchscreen) =>
  all.some((one) => one.port === port && one.usb === usb);
const without = (all: readonly Touchscreen[], these: readonly Touchscreen[]) => all.filter((one) => !isIn(these, one));

/** Whether this is the touchscreen of this panel. One that was set up before the panel knew its numbers is whichever is there. */
export const isAt = (panel: TouchPanel | undefined, { port, usb }: Touchscreen) =>
  panel?.port === port && (panel.usb === undefined || panel.usb === usb);
/** Whether another one is plugged in where that of this panel was: what is known of it was measured on that one. */
export const isReplaced = (panel: TouchPanel | undefined, all: readonly Touchscreen[]) =>
  all.some((one) => one.port === panel?.port && !isAt(panel, one));
/** The other display that had another touchscreen where this one is. Only one can have a place, so what was set up for that one goes. */
export const hadPlace = <T extends { id: string; panel?: TouchPanel }>(
  displays: readonly T[] | undefined,
  id: string,
  { port, usb }: Pick<Touchscreen, "port" | "usb">,
): T | undefined =>
  displays?.find(({ id: other, panel }) => other !== id && panel?.port === port && panel.usb && panel.usb !== usb);

/** The only one there is with these numbers, when nothing is at the place where it was. Two of the same make look alike, so it is only a guess. */
function movedFrom(port: string, usb: string | undefined, free: readonly Touchscreen[]): Touchscreen | undefined {
  const alike = free.filter((one) => one.usb === usb);
  return alike.length === 1 && !free.some((one) => one.port === port) ? alike[0] : undefined;
}
/** Where that of this panel is plugged in now, as far as one can tell. `all` are also those that other displays have. */
export const movedTo = (panel: TouchPanel | undefined, free: readonly Touchscreen[], all: readonly Touchscreen[]) =>
  panel?.usb && !all.some((one) => one.port === panel.port) ? movedFrom(panel.port, panel.usb, free) : undefined;

/** Whether everything is known of it that the set-up finds out. */
export const isWhole = (panel: TouchPanel | undefined) => panel?.turn !== undefined && panel.points !== undefined;

/** Where it begins, or goes on with what is saved. `free` are the touchscreens that no other display has. */
export function begin(panel: TouchPanel | undefined, free: readonly Touchscreen[], along: Along = {}): Now {
  // What is saved is kept until the new one is set up.
  if (isReplaced(panel, free)) return begin(undefined, free, { ...along, before: panel?.port });
  if (panel) {
    const { port, turn } = panel;
    if (isWhole(panel)) return listed(circles([port], { ...along, before: port }), free);
    return listed(turn === undefined ? circles([port], along) : start("points", along, { ports: [port], panel }), free);
  }
  const could = without(free, along.wrong ?? []);
  // Windows makes nothing of those, so there is no need to ask.
  if (could.length > 0 && could.every((one) => one.ready)) return listed(circles(portsOf(could), along), free);
  return listed(start("windows", along), free);
}

/** Begins as if nothing were known: the display is on another monitor, so its touchscreen is another one too. */
export const anew = (panel: TouchPanel | undefined, free: readonly Touchscreen[]) =>
  begin(undefined, free, panel && { before: panel.port });

/** Only the four circles, with how it lies as it is saved. That stays until the last step is done. */
export const onlyFour = ({ points: _, ...panel }: TouchPanel, free: readonly Touchscreen[]) =>
  listed(start("points", { before: panel.port }, { ports: [panel.port], panel }), free);

/** Nothing happens when it is touched. */
export const notWindows = (now: Now, free: readonly Touchscreen[]) => listed(start("which", now), free);
/** Both circles once more, or only the four. */
export const again = (now: Now) => circles([now.ports[now.at]], now);
export const pointsAgain = (now: Now) =>
  start("points", now, { ports: now.ports, panel: now.panel && { ...now.panel, points: undefined } });
/** It is right enough as it lies: the four circles only say exactly where a touch is. */
export const withoutFour = (now: Now) =>
  start("try", now, { ports: now.ports, panel: now.panel && { ...now.panel, points: undefined } });
export const another = (now: Now) => start("which", now, { isAsked: true });
/** The question before this one. Which one it is, is one when there are several. `all` are also those that other displays have. */
export const back = (now: Now, all: readonly Touchscreen[] = []) =>
  now.step !== "which" && now.seen.length + without(all, now.seen).length > 1 ? another(now) : start("windows", now);

/** This one of several was chosen. */
export function choose(now: Now, port: string, free: readonly Touchscreen[]): Now {
  const along = { ...now, wrong: now.wrong.filter((one) => one.port !== port) };
  return free.some((one) => one.port === port && one.ready) ? circles([port], along) : driver(port, free, along);
}

/** This one is meant, and another display has it. `all` are also those that other displays have. */
export const takeOver = (now: Now, port: string, all: readonly Touchscreen[]) =>
  choose({ ...now, over: port }, port, open({ over: port }, [], all));

/** Those that can be this display's: the free ones, and the one that is taken over. */
export const open = ({ over }: Pick<Now, "over">, free: readonly Touchscreen[], all: readonly Touchscreen[]) =>
  over === undefined ? free : all.filter((one) => one.port === over || isIn(free, one));

/** The display is only on another device, and nothing that is plugged in here is its touchscreen. Only the first question makes sense there. */
export const elsewhere = (now: Now): Now =>
  now.step === "windows" || now.step === "which" || now.step === "done" ? now : start("windows", now);

/** The numbers of the one that is meant. In another socket it is the same one, or one just like it. */
const numbersOf = ({ seen, ports, at }: Now) => seen.findLast((one) => one.port === ports[at])?.usb;

/** Where the one that is read now is plugged in instead. */
export function movedIn(now: Now, free: readonly Touchscreen[]): Touchscreen | undefined {
  const { step, ports, at, over } = now;
  if (isAny(now)) return undefined;
  const isRead = step === "circles" || step === "points" || step === "try";
  const usb = now.panel?.usb ?? numbersOf(now);
  return isRead && usb && over === undefined ? movedFrom(ports[at], usb, free) : undefined;
}
/** It is that one, and this goes on with it. */
export const moveTo = (now: Now, port: string): Now => ({
  ...now,
  ...{ ports: [port], at: 0, said: undefined },
  ...(now.panel && { panel: { ...now.panel, port } }),
  ...(now.before !== undefined && { before: port }),
});

/** What is new in the list: one that wasn't there before, and one that got the driver though another one was meant. */
function noticed(now: Now, free: readonly Touchscreen[]): Now {
  const { step, ports, before, were = [] } = now;
  const seen = without(free, now.seen);
  const got = step === "driver" ? free.filter(hasDriver) : [];
  const wrong = without(got, [...were, ...now.wrong]).filter(
    ({ port, usb }) => !ports.includes(port) && port !== before && usb !== numbersOf(now),
  );
  if (seen.length === 0 && wrong.length === 0) return now;
  return { ...now, seen: [...now.seen, ...seen], wrong: [...now.wrong, ...wrong] };
}

/** The touchscreens are these now: one can have another driver, come or go. */
export function listed(before: Now, free: readonly Touchscreen[]): Now {
  const now = noticed(before, free);
  if (now.step === "which") {
    const could = without(free, now.wrong);
    // One that is unplugged can be the one that is meant, so it goes on by itself only while all are there that ever were.
    const isGone = could.length < without(now.seen, now.wrong).length;
    if (now.isAsked || could.length === 0 || isGone) return now;
    if (could.every((one) => one.ready)) return circles(portsOf(could), now);
    return could.length === 1 ? driver(could[0].port, free, now) : now;
  }
  if (isAny(now)) {
    // One that came since can be it too. One that is gone can come back.
    const more = portsOf(without(free, now.wrong).filter((one) => one.ready && !now.ports.includes(one.port)));
    return more.length > 0 ? { ...now, ports: [...now.ports, ...more] } : now;
  }
  const at = free.find((one) => one.port === now.ports[now.at]);
  // It was plugged in somewhere else while it got its driver.
  const moved = free.filter((one) => one.usb === numbersOf(now) && one.ready && !isIn(now.were ?? [], one));
  const own = at ?? (now.step === "driver" && moved.length === 1 ? moved[0] : undefined);
  if (now.step === "driver") return own?.ready ? circles([own.port], now) : now;
  const isRead = now.step === "circles" || now.step === "points" || now.step === "try";
  if (!isRead || !own) return now;
  // Another one came in its place, and nothing that was touched counts for that.
  const isOther = now.panel?.usb !== undefined && now.panel.usb !== own.usb;
  return !own.ready ? driver(own.port, free, now) : isOther ? circles([own.port], now) : now;
}

/** One that got the driver by mistake, and still has it. */
export const mistaken = ({ wrong }: Now, free: readonly Touchscreen[]) =>
  free.find((one) => hasDriver(one) && isIn(wrong, one));
/** Those that were there before and aren't now. */
export const gone = ({ seen }: Now, free: readonly Touchscreen[]) => without(seen, free);

const WRONG = {
  many: "More than one finger was on it. Touch with one finger only.",
  windows: "That touch came from Windows, and not from the touchscreen that Sidegrid reads. It doesn't count here.",
  same: "That is where you touched before. Touch the circle that is shown now.",
  beside: "That was far from the circle. Touch the middle of it.",
  circles: "The two touches don't fit the circles. Start with the first one again.",
  points: "The four touches don't fit each other. Start with the first one again.",
  held: "It came down on the button and didn't press it. Tap it shortly.",
  heldOnPage:
    "It came down on the button and didn't press it. Tap it shortly. In Rust Panel, Interactive has to be on.",
  missed: "It came down beside the button. If that happens again, set the four circles again.",
};

/** What a touch on the display makes of it. `isPage`: another program can be what shows the display, and not a window of ours. */
export function touched(before: Now, { at, fingers = 1, usb, port, pressed, size }: Touch, isPage = false): Now {
  // Of several it is the one that this touch was on.
  const which = usb && isAny(before) ? before.ports.indexOf(port ?? "") : before.at;
  if (which < 0) return before;
  const now = { ...before, at: which };
  if (now.step === "which" || now.step === "driver" || now.step === "done") return now;
  const not = (why: keyof typeof WRONG, took = now.took): Now => ({ ...now, took, said: WRONG[why] });
  if (!usb) {
    if (now.step === "windows" || now.step === "circles") return start("done", now, { isWindows: true });
    return not("windows");
  }
  if (now.step === "windows") return now;
  if (fingers > 1) return not("many");
  const place = at as Place;
  if (now.step === "try") {
    if (pressed) return { ...now, step: "done", said: undefined };
    return not(!isNear(place, BUTTON) ? "missed" : isPage ? "heldOnPage" : "held");
  }
  if (now.took.some((one) => isSame(one, place))) return not("same");
  const took = [...now.took, place];
  const on = { ...now, took, said: undefined };
  if (now.step === "circles") {
    if (took.length < CIRCLES.length) return on;
    const lay = layOf(took, CIRCLES);
    if (!lay) return not("circles", []);
    const { turn, flipX } = lay;
    const numbers = numbersOf(now);
    const panel: TouchPanel = {
      port: now.ports[now.at],
      ...(numbers && { usb: numbers }),
      turn,
      ...(flipX && { flipX }),
    };
    return start("points", now, { ports: [panel.port], panel });
  }
  if (!isNear(place, POINTS[now.took.length])) return not("beside");
  if (took.length < POINTS.length) return on;
  const points = pointsOf(took, POINTS);
  if (!points || !now.panel) return not("points", []);
  // One that was begun before the panel knew its numbers has them from here on.
  const numbers = now.panel.usb ?? numbersOf(now);
  const panel = { ...now.panel, ...(numbers && { usb: numbers }), points };
  return { ...now, step: "try", panel, took: [], said: undefined, off: size && offBy(took, size) };
}

/** What is kept of it now. Nothing of one that was set up before or that another display has, until the last step is done. `costs`: nor of one that takes the place of another display's. */
export const kept = ({ step, panel, before, over }: Now, costs = false) =>
  (costs || before !== undefined || over !== undefined) && step !== "done" ? undefined : panel;

/** What is the same about two of them, however the file has it. */
const alike = (panel: TouchPanel | undefined) => {
  const { port, usb, turn, flipX = false, flipY, points = [] } = panel ?? {};
  const places = points.map(({ touch, at }) => [...touch, ...at].map((n) => n.toFixed(4)));
  return JSON.stringify([port, turn, flipX, places, ...(usb ? [usb] : []), ...(flipY ? ["flipY"] : [])]);
};

/** What this PC remembers of a set-up that isn't through. `saved`: what the display has in its settings. */
export const remembered = (now: Now, saved: TouchPanel | undefined, costs = false) =>
  now.step === "done" ? "" : JSON.stringify({ now, saved: alike(kept(now, costs) ?? saved) });

/** Whether that is of a set-up that was stopped with this saved. The file alone can't say it: a panel without points is right as it is. */
export function isStopped(text: string | null, panel: TouchPanel): boolean {
  try {
    return !isWhole(panel) && JSON.parse(text || "{}").saved === alike(panel);
  } catch {
    return false;
  }
}

/**
 * Goes on where it was closed. It begins anew when the display was changed since, when another display has the touchscreen now, and when
 * none is there. What was noticed on the way is known all the same. `all` are also those that other displays have.
 */
export function resume(
  text: string | null,
  saved: TouchPanel | undefined,
  free: readonly Touchscreen[],
  all: readonly Touchscreen[],
): Now {
  let was: { now: Now; saved: string } | undefined;
  try {
    was = JSON.parse(text || "{}");
  } catch {
    // Nothing that this wrote.
  }
  if (!was?.now?.seen) return begin(saved, free);
  const { now } = was;
  const { seen, wrong } = now;
  const could = open(now, free, all);
  const isTaken = without(all, could).some(({ port }) => now.ports.includes(port));
  const isNone = !saved && could.length === 0;
  if (was.saved !== alike(saved) || isTaken || isNone || now.step === "windows")
    return begin(saved, free, { seen, wrong });
  return listed(now, could);
}

/** How it is with the page and the touchscreen, as the server said last. */
export type How = Partial<Pick<WireTouchSetupNow, "state" | "why" | "off">>;

const HERE = "Go on in the studio.";
/** What the display shows, and what the studio says in the same words. */
export function shown(
  now: Now,
  { state, why, off }: How = {},
): WireShowsSetup & { panel?: TouchPanel; ports?: string[] } {
  const { step, ports, at, took, said, panel } = now;
  const isRead = step === "circles" || step === "points" || step === "try";
  const isOne = !isAny(now);
  const name = `${step} ${isOne && ports[at] ? at + 1 : 0} ${took.length}`;
  const reads: TouchPanel | undefined = !isRead ? undefined : step === "circles" ? { port: ports[at] } : panel;
  const base = { step: name, ...(isOne ? reads && { panel: reads } : { ports }) };
  if (off && isRead) {
    const say = howIs({ state: "off" }) as string;
    return { ...base, step: `${name} off`, say, about: "This waits until it is turned on again in the settings." };
  }
  if (isRead && state && state !== "connected") {
    const about =
      state === "missing" ? "Plug its USB cable in again, in the same socket, or go on in the studio." : HERE;
    // Another name: nothing is there to touch, so a touch right after it is back counts for nothing.
    return { ...base, step: `${name} ${state}`, say: howIs({ state, why }) as string, about };
  }
  const nth = (count: number) => `${took.length + 1} of ${count}. ${said ?? "One finger, and lift it again."}`;
  switch (step) {
    case "windows":
      return {
        ...base,
        say: "Touch the circle",
        about: said ?? "This finds out whether touch works already.",
        at: MIDDLE,
      };
    case "which":
      return { ...base, say: "Which touchscreen is this?", about: HERE };
    case "driver":
      return { ...base, say: "The touchscreen needs another driver", about: HERE };
    case "circles":
      return { ...base, say: "Touch the circle", about: nth(CIRCLES.length), at: CIRCLES[took.length] };
    case "points":
      return { ...base, say: "Touch the middle of the circle", about: nth(POINTS.length), at: POINTS[took.length] };
    case "try":
      return {
        ...base,
        say: "Press the button",
        about: said ?? "The dot is where your finger is.",
        at: BUTTON,
        button: true,
      };
    case "done":
      return { ...base, say: "Touch works", about: "Press Done in the studio." };
  }
}
