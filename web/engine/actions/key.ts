// A key: a tap, a hold, a command that has to be held or touched twice, and a key of a Stream Deck that is down as long as the finger is.
// It is told what to do, and says how that goes. No React.
import type { WireDo } from "../../formats/types";
import type { Went } from "../source";
import { type End, type Fingers, type Press, pressed, type Touched } from "./fingers";
import { Marks } from "./marks";
import { pressKey } from "./press";

/** So many ms longer than a hold is one before something is done that has to be held for. */
const SURE = 400;
/** How long the second touch, or the hold that was asked for, is waited for. */
const AGAIN = 4000;
/** So many ms after a tap another one is meant as well, also when the command of the first has no answer yet. Later it is impatience. A
 * calm double tap on a real touchscreen takes a little over 500. */
const DOUBLE = 550;
/** Two touches that come so soon after each other, in ms, are one: a finger that bounces, and nobody taps as fast. */
const BOUNCE = 80;
/** The same from when the first was let go: a finger that is lifted bounces as well, however long it was down. */
const LIFTED = 40;
/** After this long a command that has no answer yet says that it is running: most have one before. */
const SOON = 200;
/** A key of a deck goes down this much after the finger: one that swipes has moved by then. */
const RESTS = 80;
/** The same where a swipe does something of its own, as over a whole deck: there more fingers are about to. */
const RESTS_IN_SWIPE = 120;
/** How long a word stays that only says how. */
const HINT = 2500;
/** The same of why something failed whose key is gone. */
const LATE = 5000;

/** What a touch does. */
export interface Deed {
  /** The actions it is, as they were when it was touched. Left out: always the same. */
  of?: string;
  /** What it takes first, as its commands say. */
  needs?: "hold" | "twice";
  /** What is said before it is done, a line for each command: when one has words of its own for that, or when there are several. */
  ask?: string;
  /** What is said once it is done, when a command has words for it. */
  tells?: string;
  /** It starts a program or a game, runs a scene, or makes a clip: a second one while the first is on its way isn't meant. */
  isOnce?: boolean;
  /** It sends something, and how that went is worth a mark. */
  isSent?: boolean;
  /** The key of a deck that all of it is. */
  deck?: {
    deck: string;
    key: string;
    send: (command: WireDo, last?: boolean) => Promise<Went>;
    connection: string | undefined;
  };
  /** `isSure`: it was held, or touched twice. */
  run(isSure: boolean): Promise<Went>;
}

export interface Does {
  tap?: () => Deed | undefined;
  hold?: () => Deed | undefined;
}

const HOW = { hold: "Press and hold", twice: "Tap again to confirm" };
/** So many characters of each command, when several are asked about: all of them are to have room on a low display. */
const EACH = 60;

/** A question about several commands, with each of them short enough. The first line of a hold only says that it is one. */
function short(question: string, how: "hold" | "twice"): string {
  const lines = question.split("\n");
  if (lines.length <= (how === "hold" ? 2 : 1)) return question;
  const cut = (line: string) => {
    const all = [...line];
    return all.length > EACH ? `${all.slice(0, EACH - 1).join("")}…` : line;
  };
  return lines.map(cut).join("\n");
}

/** What it takes, and what is done then. */
const asking = ({ ask }: Deed, how: "hold" | "twice") =>
  short(how === "hold" ? [HOW.hold, ...(ask ? [ask] : [])].join("\n") : (ask ?? HOW.twice), how);

/** How a deed goes on that the server has a question about: what was done before it isn't asked about again. */
export function askedDeed(deed: Deed, { asks, again, why }: Went & { asks: "hold" | "twice" }): Deed {
  const ask = why
    ?.split("\n")
    .slice(asks === "hold" ? 1 : 0)
    .join("\n");
  return { ...deed, needs: asks, run: again ?? deed.run, ask: ask || undefined };
}

export class Key implements Touched {
  does: Does = {};
  readonly #node: Element;
  readonly #fingers: Fingers;
  readonly #marks: Marks;
  /** What is on its way, or waits for that. Says whether it was done. */
  #runs: Promise<boolean> | undefined;
  /** When the tap came that is on its way, and whether another one waits for it. */
  #tapped = Number.NEGATIVE_INFINITY;
  #isNext = false;
  /** When the finger came that tapped it last, and when it was let go. */
  #touched = Number.NEGATIVE_INFINITY;
  #lifted = Number.NEGATIVE_INFINITY;
  /** What waits for the second touch, or for a hold. */
  #waits: { deed: Deed; how: "hold" | "twice" } | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #isOver = false;
  /** What it is for, and a number for each time that was something else. */
  #of: unknown[] = [];
  #turn = 0;

  constructor(node: Element, fingers: Fingers) {
    this.#node = node;
    this.#fingers = fingers;
    this.#marks = new Marks(node, fingers);
  }

  close() {
    this.#isOver = true;
    this.#forget();
    this.#marks.clear();
  }

  open(does: Does, of: unknown[]) {
    if (of.length !== this.#of.length || of.some((one, i) => one !== this.#of[i])) {
      // What it waited for, and how the last one goes, is of the key that was here.
      this.close();
      this.#runs = undefined;
      this.#isNext = false;
      this.#turn++;
    }
    [this.does, this.#of, this.#isOver] = [does, of, false];
  }

  #forget() {
    clearTimeout(this.#timer);
    this.#waits = undefined;
  }

  start(): Press | undefined {
    const { came } = this.#fingers;
    const isSoon = (since: number, least: number) => since >= 0 && since < least;
    const isBounce = isSoon(came - this.#touched, BOUNCE) || isSoon(came - this.#lifted, LIFTED);
    if (isBounce || this.#node.matches(":disabled")) return undefined;
    if (this.#runs && (this.#isNext || came - this.#tapped > DOUBLE)) return undefined;
    const now = [this.does.tap?.(), this.does.hold?.()];
    // A script can have written something else on it since it was touched. Then this is the first touch of that.
    const waits = now.some((one) => one && one.of === this.#waits?.deed.of) ? this.#waits : undefined;
    const [tap, hold] = waits ? [waits.deed, undefined] : now;
    if (!tap && !hold) return undefined;
    // What has to be sure is never done on top of something else.
    if (this.#runs && [tap, hold].some((one) => one?.needs || one?.deck || one?.isOnce)) return undefined;
    this.#forget();
    this.#unmark();
    pressed(this.#node, true);
    const press =
      !waits && tap?.deck && !hold ? this.#deck(tap.deck) : this.#press(waits?.how ?? tap?.needs, { tap, hold }, waits);
    return {
      ...press,
      end: (how, say) => {
        // After one that was let go nothing bounces.
        if (how === "up") [this.#touched, this.#lifted] = [came, this.#fingers.went];
        pressed(this.#node, false);
        press.end(how, say);
      },
    };
  }

  /** Not what says that a command is running, as long as it is. */
  #unmark() {
    if (!this.#runs) this.#marks.clear();
  }

  #press(needs: Deed["needs"], { tap, hold }: { tap?: Deed; hold?: Deed }, waits: unknown): Press {
    const { came } = this.#fingers;
    let isDone = false;
    const held = this.#fingers.isHoldTaken ? undefined : (hold ?? (needs === "hold" ? tap : undefined));
    const isAsked = held !== undefined && (hold ? hold.needs === "hold" : true);
    const lasts = this.#fingers.tuning.hold + (isAsked ? SURE : 0);
    // Who holds it at once reads meanwhile what else it does.
    if (isAsked) this.#marks.show("hold", { lasts, say: held?.ask && asking(held, "hold") });
    const leave =
      held &&
      this.#fingers.after(lasts, () => {
        isDone = true;
        this.#unmark();
        if (hold?.needs === "twice") this.#wait(hold, "twice");
        else void this.#run(held, isAsked, came);
      });
    return {
      isUsed: () => isDone,
      end: (how: End, say?: string) => {
        leave?.();
        if (isDone) return;
        this.#unmark();
        // Whoever has the finger there still hears that it came to nothing.
        if (how === "lost" && say) return this.#marks.show("failed", { say });
        if (how !== "up" || !tap) return;
        if (needs === "twice" && !waits) return this.#wait(tap, "twice");
        // With a hold of its own, the next one is for what the tap does.
        if (needs === "hold")
          return hold ? this.#wait(tap, "hold") : this.#marks.say(asking(tap, "hold"), false, tap.ask ? AGAIN : HINT);
        void this.#run(tap, needs === "twice", came);
      },
    };
  }

  /** `says`: what the server asks. It knows what is in a scene. */
  #wait(deed: Deed, how: "hold" | "twice", says?: string) {
    this.#waits = { deed, how };
    this.#marks.show("again", { say: says === undefined ? asking(deed, how) : short(says, how), lasts: AGAIN });
    this.#timer = setTimeout(() => this.#forget(), AGAIN);
  }

  /** `came`: when the touch came that it is for. */
  async #run(deed: Deed, isSure: boolean, came: number) {
    const before = this.#runs;
    if (before && this.#isNext) return;
    const turn = this.#turn;
    this.#isNext = before !== undefined;
    if (!before) this.#tapped = came;
    const mine = this.#one(
      deed,
      isSure,
      before &&
        (async () => {
          const isDone = await before;
          if (turn === this.#turn) [this.#isNext, this.#tapped] = [false, came];
          return isDone;
        })(),
    );
    this.#runs = mine;
    await mine;
    if (this.#runs === mine) this.#runs = undefined;
  }

  /** After the one before it, and only when that was done. */
  async #one(deed: Deed, isSure: boolean, before: Promise<boolean> | undefined): Promise<boolean> {
    const turn = this.#turn;
    const isGone = () => this.#isOver || turn !== this.#turn;
    if (before && (!(await before) || isGone())) return false;
    const soon = deed.isSent ? setTimeout(() => !isGone() && this.#marks.show("running"), SOON) : undefined;
    let went: Went;
    try {
      went = await deed.run(isSure);
    } catch (error) {
      console.error("A touch came to nothing:", error);
      went = { isDone: false, why: "Action unavailable. Check its settings in Studio." };
    }
    clearTimeout(soon);
    if (isGone()) {
      this.#late(went);
      return false;
    }
    // It goes on with the one that waits, and says so until that is over too.
    if (this.#isNext && went.isDone && !went.asks) return true;
    this.#marks.clear();
    const { asks } = went;
    if (asks) this.#wait(askedDeed(deed, { ...went, asks }), asks, went.why);
    else if (!went.isDone) this.#marks.show("failed", { say: went.why ?? "Action failed. Check the connection." });
    else if (deed.isSent) this.#marks.show("done", deed.tells ? { say: deed.tells, lasts: HINT } : undefined);
    return went.isDone && !went.asks;
  }

  /** The key isn't there any more, as after another screen: what came to nothing is said on the page. */
  #late({ isDone, asks, why }: Went) {
    const { layer } = this.#fingers;
    if (isDone || !layer) return;
    const unsure = "This action needs confirmation, so it was skipped. Use a button of its own.";
    new Marks(layer, this.#fingers).say(asks ? unsure : (why ?? "Action failed. Check the connection."), true, LATE);
  }

  /** Down once the finger rests, and up with it. A short tap is a down and an up. */
  #deck({ deck, key, send, connection }: NonNullable<Deed["deck"]>): Press {
    let up: (() => void) | undefined;
    const turn = this.#turn;
    const said = async (command: WireDo, last?: boolean) => {
      const { isDone, why } = await send(command, last);
      const isPress = command.finger === undefined || command.finger === "down";
      if (!isDone && isPress && !this.#isOver && turn === this.#turn)
        this.#marks.show("failed", { say: why ?? "Action failed. Check the connection." });
      return isDone;
    };
    const down = () => {
      up ??= pressKey(said, connection, deck, key);
    };
    const rests = this.#fingers.swiped(this.#node) ? RESTS_IN_SWIPE : RESTS;
    const leave = this.#fingers.isHoldTaken ? undefined : this.#fingers.after(rests, down);
    return {
      isUsed: () => up !== undefined,
      end: (how, say) => {
        leave?.();
        if (how === "up") down();
        else if (how === "lost" && say) this.#marks.show("failed", { say });
        up?.();
      },
    };
  }
}
