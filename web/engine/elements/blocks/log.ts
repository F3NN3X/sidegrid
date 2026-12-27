// What the conditions of a strip said, and when. Nobody else keeps it, so it stays while another page is shown.
import type { Scope } from "../../scope";
import type { Source } from "../../source";

type Word = string | undefined;

/** Milliseconds without a look after which nobody knows what was said meanwhile. */
const GAP = 5000;

export class Log {
  /** Each word and from when on it was said, the first of them first. */
  #said: [at: number, word: Word][] = [];
  #looked = Number.NEGATIVE_INFINITY;

  /** What is said now. What is older than `span` is let go. */
  say(word: Word, now: number, span: number) {
    // A clock that was put back takes with it what came after.
    if (now < this.#looked) this.#said = this.#said.filter(([at]) => at <= now);
    else if (now - this.#looked > GAP && this.#said.at(-1)?.[1] !== undefined)
      this.#said.push([this.#looked, undefined]);
    this.#looked = now;
    if (this.#said.length === 0 || this.#said.at(-1)?.[1] !== word) this.#said.push([now, word]);
    const first = this.#said.findLastIndex(([at]) => at <= now - span);
    if (first > 0) this.#said.splice(0, first);
  }

  /** The words that were said from one moment until another. */
  between(from: number, to: number): string[] {
    return this.#said.flatMap(([at, word], i) => {
      const end = this.#said[i + 1]?.[0] ?? this.#looked;
      return word !== undefined && at < to && end >= from ? [word] : [];
    });
  }
}

/** The most that are kept for a page: of cards that are gone too. */
const MOST = 40;
const all = new WeakMap<Source, Map<string, Log>>();

/** The one of these conditions on this card. */
export function logOf({ source, card }: Scope, held: object): Log {
  const logs = all.get(source) ?? new Map<string, Log>();
  all.set(source, logs);
  const key = `${card.id} ${JSON.stringify([card.settings, held])}`;
  const log = logs.get(key) ?? new Log();
  // The one that was asked for last goes last.
  logs.delete(key);
  if (logs.size >= MOST) logs.delete(logs.keys().next().value as string);
  logs.set(key, log);
  return log;
}
