// Whether a text is a script that can be read, for who writes one. It has a worker of its own: what is wrong with it harms no card.
import wasmAddress from "@jitl/quickjs-wasmfile-release-sync/wasm?url";
import { PATIENCE } from "./limits";
import type { FromWorker, Mistake, ToWorker } from "./messages";

export class Looker {
  #worker: Promise<Worker> | undefined;
  #last: Promise<unknown> = Promise.resolve();

  /** Throws when it can't be told. */
  mistake(source: string): Promise<Mistake | undefined> {
    const next = this.#last.then(async () => {
      this.#worker ??= begin();
      try {
        const worker = await this.#worker;
        const answer = said(worker, "looked");
        worker.postMessage({ is: "look", source } satisfies ToWorker);
        const { mistake, isBroken } = await answer;
        // The next one gets another worker.
        if (isBroken) this.close();
        return mistake;
      } catch (error) {
        this.close();
        throw error;
      }
    });
    this.#last = next.catch(() => {});
    return next;
  }

  close() {
    void this.#worker?.then((worker) => worker.terminate()).catch(() => {});
    this.#worker = undefined;
  }
}

async function begin(): Promise<Worker> {
  const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module", name: "scripts" });
  try {
    const answer = await fetch(wasmAddress);
    if (!answer.ok) throw new Error(`server returned HTTP ${answer.status}`);
    const wasm = await answer.arrayBuffer();
    const awake = said(worker, "awake");
    worker.postMessage({ is: "start", wasm, isWatched: false } satisfies ToWorker, [wasm]);
    await awake;
    return worker;
  } catch (error) {
    worker.terminate();
    throw error;
  }
}

/** The next time it says this. */
function said<K extends FromWorker["is"]>(worker: Worker, is: K): Promise<Extract<FromWorker, { is: K }>> {
  const stop = new AbortController();
  const { signal } = stop;
  return new Promise<Extract<FromWorker, { is: K }>>((done, failed) => {
    const timer = setTimeout(() => failed(new Error("script worker not responding")), PATIENCE);
    signal.addEventListener("abort", () => clearTimeout(timer));
    const hear = ({ data }: MessageEvent<FromWorker>) => {
      if (data.is === is) done(data as Extract<FromWorker, { is: K }>);
      else if (data.is === "failed") failed(new Error(data.why));
    };
    worker.addEventListener("message", hear, { signal });
    worker.addEventListener("error", ({ message }) => failed(new Error(message)), { signal });
  }).finally(() => stop.abort());
}
