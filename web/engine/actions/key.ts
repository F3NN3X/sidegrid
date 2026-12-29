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

export class Key implements Touched {
  does: Does = {};
  readonly #node: Element;
  readonly #fingers: Fingers;
  readonly #marks: Marks;
  #isRunning = false;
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
      this.#isRunning = false;
      this.#turn++;
    }
    [this.does, this.#of, this.#isOver] = [does, of, false];
  }

  #forget() {
    clearTimeout(this.#timer);
    this.#waits = undefined;
  }

  start(): Press | undefined {
    if (this.#isRunning || this.#node.matches(":disabled")) return undefined;
    const now = [this.does.tap?.(), this.does.hold?.()];
    // A script can have written something else on it since it was touched. Then this is the first touch of that.
    const waits = now.some((one) => one && one.of === this.#waits?.deed.of) ? this.#waits : undefined;
    const [tap, hold] = waits ? [waits.deed, undefined] : now;
    if (!tap && !hold) return undefined;
    this.#forget();
    this.#marks.clear();
    pressed(this.#node, true);
    const press =
      !waits && tap?.deck && !hold ? this.#deck(tap.deck) : this.#press(waits?.how ?? tap?.needs, { tap, hold }, waits);
    return {
      ...press,
      end: (how, say) => {
        pressed(this.#node, false);
        press.end(how, say);
      },
    };
  }

  #press(needs: Deed["needs"], { tap, hold }: { tap?: Deed; hold?: Deed }, waits: unknown): Press {
    let isDone = false;
    const held = this.#fingers.isHoldTaken ? undefined : (hold ?? (needs === "hold" ? tap : undefined));
    const isAsked = held !== undefined && (hold ? hold.needs === "hold" : true);
    const lasts = this.#fingers.tuning.hold + (isAsked ? SURE : 0);
    if (isAsked) this.#marks.show("hold", { lasts });
    const leave =
      held &&
      this.#fingers.after(lasts, () => {
        isDone = true;
        this.#marks.clear();
        if (hold?.needs === "twice") this.#wait(hold, "twice");
        else void this.#run(held, isAsked);
      });
    return {
      isUsed: () => isDone,
      end: (how: End, say?: string) => {
        leave?.();
        if (isDone) return;
        this.#marks.clear();
        // Whoever has the finger there still hears that it came to nothing.
        if (how === "lost" && say) return this.#marks.show("failed", { say });
        if (how !== "up" || !tap) return;
        if (needs === "twice" && !waits) return this.#wait(tap, "twice");
        // With a hold of its own, the next one is for what the tap does.
        if (needs === "hold") return hold ? this.#wait(tap, "hold") : this.#marks.say(HOW.hold, false, HINT);
        void this.#run(tap, needs === "twice");
      },
    };
  }

  #wait(deed: Deed, how: "hold" | "twice") {
    this.#waits = { deed, how };
    this.#marks.show("again", { say: HOW[how], lasts: AGAIN });
    this.#timer = setTimeout(() => this.#forget(), AGAIN);
  }

  async #run(deed: Deed, isSure: boolean) {
    this.#isRunning = true;
    const turn = this.#turn;
    const isGone = () => this.#isOver || turn !== this.#turn;
    const soon = deed.isSent ? setTimeout(() => !isGone() && this.#marks.show("running"), SOON) : undefined;
    let went: Went;
    try {
      went = await deed.run(isSure);
    } catch (error) {
      console.error("A touch came to nothing:", error);
      went = { isDone: false, why: "Action unavailable. Check its settings in Studio." };
    }
    clearTimeout(soon);
    if (turn === this.#turn) this.#isRunning = false;
    if (isGone()) return this.#late(went);
    this.#marks.clear();
    if (went.asks) this.#wait({ ...deed, run: went.again ?? deed.run }, went.asks);
    else if (!went.isDone) this.#marks.show("failed", { say: went.why ?? "Action failed. Check the connection." });
    else if (deed.isSent) this.#marks.show("done");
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
