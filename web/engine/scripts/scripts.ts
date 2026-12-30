// The page's end of the one worker of a stage. Whoever has scripts, the effects or a card, gives them to it here. It starts the worker when
// there are any, and ends it when it is silent. Which script made it silent isn't known then, so from now on the worker says whose turn it
// is, and the next time it is. The others begin again in a new one.
import wasmAddress from "@jitl/quickjs-wasmfile-release-sync/wasm?url";
import type { ToEffects } from "../effects/messages";
import { PATIENCE, SILENCE, TIMES } from "./limits";
import type { FromWorker, ToWorker } from "./messages";
import type { ToWidget } from "./widget";

type Said = Extract<FromWorker, { is: "said" }>["say"];
/** What somebody says to its own scripts. */
export type ToOwn = { effects: ToEffects } | { widget: ToWidget };

/** Somebody who has scripts in the worker. */
export interface Owner {
  /** The worker is there, or it is another one: says all there is to say from the start. */
  begin(): void;
  hear(say: Said): void;
  /** A name for one of its scripts that stays the same when it begins again. */
  nameOf(script: number): string;
  /** This one is over, for good. */
  stop(script: number, why: string): void;
  /** All of its scripts are over for a while. */
  rest(why: string): void;
  /** None of them can run. */
  failed(why: string): void;
}

/** Late by so many milliseconds, a sign of life says that the page itself has too much to do. That often within so many of them. */
const [LATE, LATE_TIMES, LATE_OF] = [60, 3, 10];
/** A page that was busy itself looks once more, after what has come meanwhile was read. */
const ONCE_MORE = 100;
/** Milliseconds after which a silence doesn't count any more. */
const FORGOTTEN = 3_600_000;
/** So often a script has to be silent in its own turn: a PC that is busy can make any of them so once. */
const GUILTY = 2;
/** Milliseconds the worker stays without scripts: the next page may have some. */
const LINGER = 1000;

let isSaid = false;
/** Whether this browser can run scripts and draw in a worker. It is said once when it can't. */
export function canRun(): boolean {
  const can =
    typeof Worker !== "undefined" &&
    typeof OffscreenCanvas !== "undefined" &&
    typeof WebAssembly !== "undefined" &&
    "transferControlToOffscreen" in HTMLCanvasElement.prototype;
  if (!can && !isSaid) console.info("Update your browser to enable theme effects.");
  isSaid ||= !can;
  return can;
}

export class Scripts {
  /** By their numbers in the worker, another one each time they begin. */
  readonly #owners = new Map<number, Owner>();
  #last = 0;
  #worker: Worker | undefined;
  #isAwake = false;
  #watch: ReturnType<typeof setTimeout> | undefined;
  #next: ReturnType<typeof setTimeout> | undefined;
  #lingers: ReturnType<typeof setTimeout> | undefined;
  /** How much the worker was told. */
  #told = 0;
  /** Whose turn it is, when the worker says so. */
  #turn: { of: number; script: number } | undefined;
  /** When the worker was silent, and in whose turn. */
  #silences: { name?: string; at: number }[] = [];
  /** When it failed, lately: one that fails now and then over days begins again each time. */
  #broken: number[] = [];
  /** The least a sign of life has been under way, and how late the last ones were. */
  #way = Number.POSITIVE_INFINITY;
  #late: boolean[] = [];

  /** Takes somebody with scripts, who begins when the worker is there. One that is here already begins again. */
  add(owner: Owner) {
    this.#take(owner);
    clearTimeout(this.#lingers);
    this.#owners.set(++this.#last, owner);
    if (this.#isAwake) owner.begin();
    else if (!this.#worker && this.#next === undefined) this.#begin();
  }

  /** Lets go of somebody. Nothing is heard of them any more. */
  remove(owner: Owner) {
    this.#take(owner);
    if (this.#owners.size > 0) return;
    clearTimeout(this.#lingers);
    this.#lingers = setTimeout(() => this.#clear(), LINGER);
  }

  #take(owner: Owner) {
    const of = this.#numberOf(owner);
    if (of === undefined) return;
    this.#owners.delete(of);
    if (this.#isAwake) this.#send({ is: "end", of });
  }

  close() {
    this.#owners.clear();
    clearTimeout(this.#lingers);
    this.#clear();
  }

  /** Says something to the worker, for scripts that have begun there. */
  tell(owner: Owner, to: ToOwn, given: Transferable[] = []) {
    const of = this.#numberOf(owner);
    if (of === undefined || !this.#isAwake) return;
    if ("effects" in to) this.#send({ is: "effects", of, say: to.effects }, given);
    else this.#send({ is: "widget", of, say: to.widget }, given);
  }

  #numberOf = (owner: Owner) => [...this.#owners].find(([, one]) => one === owner)?.[0];

  /** Ends the worker. */
  #clear() {
    clearTimeout(this.#watch);
    clearTimeout(this.#next);
    [this.#watch, this.#next, this.#isAwake, this.#turn] = [undefined, undefined, false, undefined];
    this.#worker?.terminate();
    this.#worker = undefined;
  }

  #send(message: ToWorker, given: Transferable[] = []) {
    this.#told++;
    this.#worker?.postMessage(message, given);
    // It has something to do now. When it is busy already, it is waited for as it is.
    if (this.#isAwake && this.#watch === undefined) this.#expect(SILENCE);
  }

  #begin() {
    this.#clear();
    if (this.#owners.size === 0) return;
    [this.#way, this.#late, this.#told] = [Number.POSITIVE_INFINITY, [], 0];
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module", name: "scripts" });
    this.#worker = worker;
    worker.onmessage = ({ data }: MessageEvent<FromWorker>) => {
      if (this.#worker === worker) this.#hear(data);
    };
    worker.onerror = (event) => {
      event.preventDefault();
      if (this.#worker === worker) this.#fails(event.message || "the worker can't be loaded");
    };
    this.#expect(PATIENCE);
    void this.#start(worker);
  }

  async #start(worker: Worker) {
    try {
      // A file of the app's own, which the browser keeps.
      const answer = await fetch(wasmAddress);
      if (!answer.ok) throw new Error(`server returned HTTP ${answer.status}`);
      const wasm = await answer.arrayBuffer();
      if (this.#worker === worker) this.#send({ is: "start", wasm, isWatched: this.#isWatched }, [wasm]);
    } catch (error) {
      if (this.#worker === worker) this.#fails(String(error));
    }
  }

  /** Whether the worker is to say whose turn it is. */
  get #isWatched() {
    return this.#silences.some(({ at }) => performance.now() - at < FORGOTTEN);
  }

  #hear(message: FromWorker) {
    if (message.is === "beat") this.#beats(message.at);
    else if (message.is === "turn") {
      const { of, script } = message;
      this.#turn = of === undefined || script === undefined ? undefined : { of, script };
      this.#expect(SILENCE);
    } else if (message.is === "awake") {
      this.#isAwake = true;
      this.#expect(SILENCE);
      for (const owner of [...this.#owners.values()]) owner.begin();
    } else if (message.is === "asleep") this.#sleeps(message.heard);
    else if (message.is === "broken") this.#begin();
    else if (message.is === "said") this.#owners.get(message.of)?.hear(message.say);
    else if (message.is === "failed") this.#fails(message.why);
  }

  /** It has nothing to do, unless something is on its way to it. */
  #sleeps(heard: number) {
    if (heard < this.#told) return;
    clearTimeout(this.#watch);
    this.#watch = undefined;
    // How long a sign is under way is told anew after a rest.
    [this.#way, this.#late] = [Number.POSITIVE_INFINITY, []];
  }

  #beats(at: number) {
    this.#expect(SILENCE);
    const way = performance.timeOrigin + performance.now() - at;
    this.#way = Math.min(this.#way, way);
    this.#late.push(way - this.#way > LATE);
    if (this.#late.length > LATE_OF) this.#late.shift();
    if (this.#late.filter(Boolean).length < LATE_TIMES) return;
    // Values and touch come first.
    this.#late = [];
    this.#send({ is: "behind" });
  }

  /** Waits for the next sign of life. */
  #expect(ms: number) {
    clearTimeout(this.#watch);
    this.#watch = setTimeout(() => {
      this.#watch = setTimeout(() => this.#silence(), ONCE_MORE);
    }, ms - ONCE_MORE);
  }

  #silence() {
    if (!this.#isAwake) return this.#fails("the worker doesn't begin");
    const [at, turn] = [performance.now(), this.#turn];
    const owner = turn && this.#owners.get(turn.of);
    const name = turn && owner?.nameOf(turn.script);
    this.#silences = [...this.#silences.filter((one) => at - one.at < FORGOTTEN), { name, at }];
    const times = this.#silences.filter((one) => one.name === name).length;
    // It is ended first, so nobody says anything to it any more. All of them begin again.
    this.#clear();
    if (turn && owner && times >= GUILTY) owner.stop(turn.script, "it stopped responding");
    else if (!owner && times > TIMES) {
      this.#silences = [];
      for (const one of [...this.#owners.values()]) one.rest("they don't answer, and it isn't known why");
    }
    if (!this.#worker) this.#begin();
  }

  #fails(why: string) {
    this.#clear();
    const at = performance.now();
    this.#broken = [...this.#broken.filter((one) => at - one < FORGOTTEN), at];
    if (this.#broken.length >= TIMES) {
      this.#broken = [];
      const all = [...this.#owners.values()];
      this.#owners.clear();
      for (const owner of all) owner.failed(why);
      return;
    }
    this.#next = setTimeout(() => {
      this.#next = undefined;
      this.#begin();
    }, 1000 * this.#broken.length);
  }
}
