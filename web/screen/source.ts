// What this display gives the engine: the live connection, and what else is asked of the server for a screen.
import type { Source } from "../engine/source.ts";
import type { Live } from "../engine/values/live.ts";
import type { WireHistory } from "../formats/types.ts";
import { ask, send } from "./server.ts";

/** Where a file is that a screen names. */
function address(name: string): string | undefined {
  const [from, own] = [name.slice(0, name.indexOf("/")), encodeURIComponent(name.slice(name.indexOf("/") + 1))];
  if (from === "files") return `/api/screen/files/${own}`;
  return from === "mine" ? `/api/library/${own}` : undefined;
}

async function asked(path: string | undefined): Promise<Response | undefined> {
  // Without an answer the place stays empty. What is live comes by itself when the server is back.
  const answer = path === undefined ? undefined : await ask(path).catch(() => undefined);
  return answer?.ok ? answer : undefined;
}

export function sourceOf(live: Live, wonder: Source["wonder"]): Source {
  return {
    values: live,
    clock: {
      now: Date.now,
      every(ms, tick) {
        const timer = setInterval(tick, ms);
        return () => clearInterval(timer);
      },
    },
    async history(name, minutes) {
      const answer = await ask(`/api/history?${new URLSearchParams({ name, span: String(minutes) })}`);
      // The server is busy or not well, and will be again.
      if (answer.status >= 500 || answer.status === 429) throw new Error(`the server says ${answer.status}`);
      return answer.ok ? ((await answer.json()) as WireHistory) : undefined;
    },
    wonder,
    file: async (name) => (await asked(address(name)))?.blob(),
    run: async (command) => (await send("/api/do", command).catch(() => undefined))?.ok ?? false,
  };
}
