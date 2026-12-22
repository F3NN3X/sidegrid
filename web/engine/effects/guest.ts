// The closed room of one effect: a QuickJS of its own, with its own memory and an end to its time. It has the language and nothing else: no
// page, no network, no clock, and nobody who would load it another file. A frame is one text in and one text out.
import type { QuickJSContext, QuickJSHandle, QuickJSRuntime, QuickJSWASMModule } from "quickjs-emscripten-core";
import KIT from "./kit.js?raw";
import { LOAD_MS, LONGEST, MEMORY, MOST_MARKS, STACK } from "./limits";
import type { CardSeen, Happened, Level } from "./messages";

export interface Frame {
  t: number;
  dt: number;
  size?: { w: number; h: number };
  cards?: CardSeen[];
  isNew?: boolean;
  events?: Happened[];
}

export interface Answer {
  /** What it wants drawn, as it wrote it. Undefined when it had no time to finish. */
  text?: string;
  /** It ran out of its time, or wrote more than anybody reads. */
  isOver: boolean;
  /** Why it can't go on. */
  fault?: string;
}

/** What an error says is a stranger's text: a short one, on one line. */
const LONGEST_SAY = 200;

const ROOM = {
  BaseObjects: true,
  Eval: true,
  JSON: true,
  MapSet: true,
  // A module needs it to begin. Nothing that waits for one ever runs.
  Promise: true,
  RegExp: true,
  StringNormalize: true,
  TypedArrays: true,
} as const;

export class Guest {
  readonly #runtime: QuickJSRuntime;
  readonly #context: QuickJSContext;
  readonly #clock: () => number;
  #step: QuickJSHandle | undefined;
  #end = Number.POSITIVE_INFINITY;

  /** Throws why the effect can't begin. */
  constructor(
    quickjs: QuickJSWASMModule,
    source: string,
    given: { level: Level; options: Record<string, string | number>; seed: number },
    clock = () => performance.now(),
  ) {
    this.#clock = clock;
    this.#runtime = quickjs.newRuntime();
    this.#runtime.setMemoryLimit(MEMORY);
    this.#runtime.setMaxStackSize(STACK);
    this.#runtime.setInterruptHandler(() => clock() > this.#end);
    this.#context = this.#runtime.newContext({ intrinsics: ROOM });
    try {
      this.#begin(source, JSON.stringify({ ...given, most: MOST_MARKS }));
    } catch (error) {
      this.close();
      throw error;
    }
  }

  #begin(source: string, given: string) {
    const context = this.#context;
    const kit = this.#read(KIT, "kit.js");
    const text = context.newString(given);
    const tools = this.#held(context.callFunction(kit, context.undefined, text));
    for (const one of [kit, text]) one.dispose();
    this.#step = context.getProp(tools, "step");
    const fx = context.getProp(tools, "fx");
    tools.dispose();
    this.#end = this.#clock() + LOAD_MS;
    try {
      const effect = this.#read(source, "effect.js");
      const said = context.callFunction(effect, context.undefined, fx);
      effect.dispose();
      this.#held(said).dispose();
    } finally {
      this.#end = Number.POSITIVE_INFINITY;
      fx.dispose();
    }
  }

  /** The function a module exports by default. */
  #read(source: string, name: string): QuickJSHandle {
    const context = this.#context;
    const module = this.#held(context.evalCode(source.replace(/^\uFEFF/, ""), name, { type: "module" }));
    const made = context.getProp(module, "default");
    module.dispose();
    if (context.typeof(made) === "function") return made;
    made.dispose();
    throw new Error("it exports no function by default");
  }

  /** What came of it, or an error with what the effect's own says. */
  #held(result: ReturnType<QuickJSContext["evalCode"]>): QuickJSHandle {
    if (!result.error) return result.value;
    throw new Error(this.#why(result.error));
  }

  #why(error: QuickJSHandle): string {
    const read = (field: string) => {
      const found = this.#context.getProp(error, field);
      const text = this.#context.typeof(found) === "string" ? this.#context.getString(found) : "";
      found.dispose();
      return text;
    };
    try {
      const said = read("message").slice(0, LONGEST_SAY).replace(/\s+/g, " ");
      if (said === "interrupted") return TOO_SLOW;
      return said === "out of memory" ? "it takes too much memory" : `it failed: ${said || "it doesn't say why"}`;
    } catch {
      return "it failed";
    } finally {
      error.dispose();
    }
  }

  frame(frame: Frame, ms: number): Answer {
    const context = this.#context;
    if (!this.#step) return { isOver: false, fault: "it is over" };
    const told = context.newString(JSON.stringify(frame));
    this.#end = this.#clock() + ms;
    const result = context.callFunction(this.#step, context.undefined, told);
    told.dispose();
    // What an error says can be a script of its own, so there is no more time for that either.
    const why = result.error && this.#why(result.error);
    this.#end = Number.POSITIVE_INFINITY;
    if (result.error) {
      return why === TOO_SLOW ? { isOver: true } : { isOver: false, fault: why };
    }
    const answer = result.value;
    const isRead = context.typeof(answer) === "string";
    const length = isRead ? context.getProp(answer, "length") : undefined;
    const isLong = length !== undefined && context.getNumber(length) > LONGEST;
    length?.dispose();
    const text = isRead && !isLong ? context.getString(answer) : undefined;
    answer.dispose();
    return isRead ? { text, isOver: isLong } : { isOver: false, fault: "it failed" };
  }

  close() {
    this.#step?.dispose();
    this.#step = undefined;
    this.#context.dispose();
    this.#runtime.dispose();
  }
}

export const TOO_SLOW = "it is too slow";
