// The closed room of one script, an effect or a widget's: a QuickJS of its own, with its own memory and an end to its time. It has the
// language and nothing else: no page, no network, no clock, and nobody who would load it another file. A step is one text in and one text
// out. What a script finds there is made by its kit, which runs in the room before it.
import type { QuickJSContext, QuickJSHandle, QuickJSRuntime, QuickJSWASMModule } from "quickjs-emscripten-core";
import DRAWING from "./drawing.js?raw";
import { LOAD_MS, LONGEST, MEMORY, STACK } from "./limits";
import type { Mistake } from "./messages";

export interface Answer {
  /** What it says, as it wrote it. Undefined when it had no time to finish. */
  text?: string;
  /** It ran out of its time, or wrote more than anybody reads. */
  isOver: boolean;
  /** It was the time. */
  isLate?: boolean;
  /** Why it can't go on. */
  fault?: string;
  /** The sandbox itself gave way: nothing in this worker can be used any more, and this room can't even be closed. */
  isBroken?: boolean;
}

/** Why a script can't begin. */
export class Fault extends Error {
  readonly isBroken: boolean;
  constructor(why: string, isBroken = false) {
    super(why);
    this.isBroken = isBroken;
  }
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

  /** `kit` makes `begin`, which is given what the script exports, and `step`, out of `given`. Throws why the script can't begin. */
  constructor(
    quickjs: QuickJSWASMModule,
    source: string,
    { kit, given }: { kit: string; given: object },
    clock = () => performance.now(),
  ) {
    this.#clock = clock;
    this.#runtime = quickjs.newRuntime();
    this.#runtime.setMemoryLimit(MEMORY);
    this.#runtime.setMaxStackSize(STACK);
    this.#runtime.setInterruptHandler(() => clock() > this.#end);
    this.#context = this.#runtime.newContext({ intrinsics: ROOM });
    try {
      this.#begin(source, kit, JSON.stringify(given));
    } catch (error) {
      if (!(error instanceof Fault)) throw new Fault(BROKEN, true);
      this.close();
      throw error;
    }
  }

  #begin(source: string, kit: string, given: string) {
    const context = this.#context;
    const [make, drawing, text] = [this.#exported(kit), this.#exported(DRAWING), context.newString(given)];
    const tools = this.#held(context.callFunction(make, context.undefined, text, drawing));
    for (const one of [make, drawing, text]) one.dispose();
    this.#step = context.getProp(tools, "step");
    const begin = context.getProp(tools, "begin");
    tools.dispose();
    this.#end = this.#clock() + LOAD_MS;
    try {
      const module = this.#read(source, "script.js");
      const said = context.callFunction(begin, context.undefined, module);
      module.dispose();
      this.#held(said).dispose();
    } finally {
      this.#end = Number.POSITIVE_INFINITY;
      begin.dispose();
    }
  }

  /** What a module of ours exports by default. */
  #exported(source: string): QuickJSHandle {
    const module = this.#read(source, "kit.js");
    const made = this.#context.getProp(module, "default");
    module.dispose();
    return made;
  }

  #read = (source: string, name: string): QuickJSHandle =>
    this.#held(this.#context.evalCode(source.replace(/^\uFEFF/, ""), name, { type: "module" }));

  /** What came of it, or an error with what the script's own says. */
  #held(result: ReturnType<QuickJSContext["evalCode"]>): QuickJSHandle {
    if (!result.error) return result.value;
    throw new Fault(this.#why(result.error));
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

  /** `most`: letters of an answer that are read. */
  step(given: object, ms: number, most = LONGEST): Answer {
    try {
      return this.#answer(given, ms, most);
    } catch {
      this.#step = undefined;
      return { isOver: false, fault: BROKEN, isBroken: true };
    }
  }

  #answer(given: object, ms: number, most: number): Answer {
    const context = this.#context;
    if (!this.#step) return { isOver: false, fault: "it is over" };
    const told = context.newString(JSON.stringify(given));
    this.#end = this.#clock() + ms;
    const result = context.callFunction(this.#step, context.undefined, told);
    told.dispose();
    // What an error says can be a script of its own, so there is no more time for that either.
    const why = result.error && this.#why(result.error);
    this.#end = Number.POSITIVE_INFINITY;
    if (result.error) {
      return why === TOO_SLOW ? { isOver: true, isLate: true } : { isOver: false, fault: why };
    }
    const answer = result.value;
    const isRead = context.typeof(answer) === "string";
    const length = isRead ? context.getProp(answer, "length") : undefined;
    const isLong = length !== undefined && context.getNumber(length) > most;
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

/**
 * Reads a script in a room that is only for that, and runs nothing of it. No mistake: it can be read. `isBroken`: the sandbox itself gave
 * way, and nothing in this worker can be used any more.
 */
export function mistakeIn(quickjs: QuickJSWASMModule, source: string): { mistake?: Mistake; isBroken?: boolean } {
  let mistake: Mistake | undefined;
  let isRead = false;
  try {
    const runtime = quickjs.newRuntime();
    runtime.setMemoryLimit(MEMORY);
    runtime.setMaxStackSize(STACK);
    const context = runtime.newContext({ intrinsics: ROOM });
    const how = { type: "module", compileOnly: true } as const;
    const result = context.evalCode(source.replace(/^\uFEFF/, ""), "view.js", how);
    if (result.error) {
      const { message, lineNumber } = context.dump(result.error) as { message?: unknown; lineNumber?: unknown };
      const why = String(message ?? "it doesn't say why").slice(0, LONGEST_SAY);
      mistake = { line: typeof lineNumber === "number" ? lineNumber : 1, why };
    }
    isRead = true;
    (result.error ?? result.value).dispose();
    context.dispose();
    runtime.dispose();
    return { mistake };
  } catch {
    return { mistake: isRead ? mistake : { line: 1, why: BROKEN }, isBroken: true };
  }
}

export const TOO_SLOW = "it is too slow";
const BROKEN = "it goes too deep into itself";
