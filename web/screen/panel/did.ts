// What the touches on a display led to, for whoever looks for a fault: which command or page, and how that went.
import type { Source, Went } from "../../engine/source.ts";

const MOST = 3;

export class Did {
  /** The last ones, the newest last. */
  lines: string[] = [];
  readonly #heard = new Set<() => void>();

  hear = (heard: () => void) => {
    this.#heard.add(heard);
    return () => void this.#heard.delete(heard);
  };

  async #follow(what: string, going: Promise<Went>): Promise<Went> {
    const went = await going;
    this.lines = [...this.lines, `${what}: ${went.isDone ? "done" : (went.why ?? "not done")}`].slice(-MOST);
    for (const heard of this.#heard) heard();
    return went;
  }

  /** The same source, whose commands are written down here. */
  of = (source: Source): Source => ({
    ...source,
    run: (command, last) => {
      const { do: name, finger } = command;
      const going = source.run(command, last);
      // That a finger is still there is said again and again.
      return finger === "still" ? going : this.#follow(finger ? `${name}, ${finger}` : name, going);
    },
    touch: (touch) =>
      this.#follow(
        touch.page ? `Page ${touch.page}` : touch.screen ? `Screen ${touch.screen}` : "Touch",
        source.touch(touch),
      ),
    answer: (answer) => this.#follow("Answer to an agent", source.answer(answer)),
  });
}
