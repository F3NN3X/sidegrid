// Waits for a document to be read or saved.
import type { Doc, State } from "./document.ts";

interface Waits {
  /** The server is gone, or can't do it now. Whether it is waited for all the same. */
  waits: (is: "gone" | "waiting") => boolean;
  /** Ends the waiting: then it is how it stands at that moment. */
  signal?: AbortSignal;
}

/** How it stands once the server has said something: read, saved or refused. */
export function settled<T extends object>(file: Doc<T>, { waits, signal }: Waits): Promise<State<T>> {
  return new Promise((done) => {
    let stop = () => {};
    const look = () => {
      const now = file.state();
      if (!signal?.aborted) {
        if ((now.is === "gone" || now.is === "waiting") && waits(now.is)) return;
        if (now.is === "reading" || now.is === "saving") return;
      }
      done(now);
      // It can be there at once, before anybody knows how to stop.
      queueMicrotask(() => stop());
    };
    const end = file.listen(look);
    signal?.addEventListener("abort", look);
    stop = () => {
      end();
      signal?.removeEventListener("abort", look);
    };
    look();
  });
}
