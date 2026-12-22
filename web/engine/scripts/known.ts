// What was found out about scripts, for as long as the page is there: another theme or another page for a while makes none of it good. Pure,
// but for the clock.
import { LONGEST_REST, REST } from "./limits";

const MINUTE = 60_000;
const after = (times: number) => Math.min(REST * 2 ** times, LONGEST_REST);

export class Known {
  /** Those that stay off, by their names, and why. */
  readonly stopped = new Map<string, string>();
  /** How often each had to rest, why, and until when, as performance.now() says it. */
  readonly #rests = new Map<string, { times: number; until: number; why: string }>();

  /** Milliseconds that it still rests, and why. Undefined when it doesn't. */
  resting(name: string): { ms: number; why: string } | undefined {
    const last = this.#rests.get(name);
    const ms = (last?.until ?? 0) - performance.now();
    return last && ms > 0 ? { ms, why: last.why } : undefined;
  }

  /** It does no harm, so it is tried again after some minutes, and each time after more. Gives how many. */
  rest(name: string, why: string): number {
    const last = this.#rests.get(name);
    // One that went well for longer than it rested begins with short rests again.
    const wentWell = last && performance.now() - last.until > after(last.times - 1) * MINUTE;
    const before = wentWell ? 0 : (last?.times ?? 0);
    const minutes = after(before);
    this.#rests.set(name, { times: before + 1, until: performance.now() + minutes * MINUTE, why });
    return minutes;
  }
}
