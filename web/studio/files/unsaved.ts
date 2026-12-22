import type { Part } from "./parts.ts";

/** What a window hasn't saved of one document. */
export interface Copy {
  /** The version it was made from. Left out when there was no file. */
  from?: string;
  /** Some of it was sent, and no answer had come yet: it can have been in the file, and taken out again since. */
  isSent: boolean;
  parts: Part[];
  /** It is put back whole or not at all. */
  isWhole?: boolean;
  /** It is from before a backup was put back, and stays until the user takes or drops it, also when the document goes. */
  isOffered?: boolean;
}

/** What a window that is closed kept, or what is only offered since a backup was put back. */
export interface Left extends Copy {
  /** Where it is in the browser. Left out: it is only in the page. */
  place?: string;
  /** Whether it is still in the browser: another window can have taken or dropped it. */
  isThere: () => boolean;
  /** Takes it out of the browser. */
  forget: () => void;
}

/**
 * What isn't saved yet, kept in the browser until it is. Each window has its own place: it holds a lock with its name while it is open,
 * so what a closed window left is told from what another one is still working on.
 */
export class Unsaved {
  readonly #me = newName();
  readonly #storage: Storage;
  readonly #locks: LockManager | undefined;

  constructor(storage: Storage, locks: LockManager | undefined) {
    this.#storage = storage;
    this.#locks = locks;
    void locks?.request(this.#me, () => new Promise(() => {}));
  }

  /** Instead of what this window kept of it before. Without a copy there is nothing to keep. */
  keep(path: string, copy?: Copy) {
    const place = `${startOf(path)}${this.#me}`;
    try {
      if (copy) this.#storage.setItem(place, JSON.stringify(copy));
      else this.#storage.removeItem(place);
    } catch {
      // The browser has no room. It is still in the page, and goes to the server from there.
    }
  }

  /** Keeps it in a place of its own, for whichever window has the document open then. */
  offer(path: string, copy: Copy): Left {
    const place = `${startOf(path)}${newName()}`;
    // It can have been sent, so no window puts it on by itself.
    const offered = { ...copy, isSent: true, isOffered: true };
    try {
      this.#storage.setItem(place, JSON.stringify(offered));
      return this.#leftAt(place, offered);
    } catch {
      return { ...copy, isThere: () => true, forget: () => {} };
    }
  }

  #leftAt(place: string, copy: Copy): Left {
    const forget = () => this.#storage.removeItem(place);
    return { ...copy, place, isThere: () => this.#storage.getItem(place) !== null, forget };
  }

  /** Whether this window keeps something by that name. */
  readonly isOwn = (name: string) => name.startsWith("unsaved ") && name.endsWith(` ${this.#me}`);

  /** What windows that are closed didn't get saved. What can't be read is thrown away. */
  async left(path: string): Promise<Left[]> {
    const open = new Set((await this.#locks?.query())?.held?.map(({ name }) => name)).add(this.#me);
    const closed = this.#places(path).filter((place) => !open.has(place.slice(startOf(path).length)));
    return closed.flatMap((place) => {
      const copy = copyOf(this.#storage.getItem(place));
      if (!copy) this.#storage.removeItem(place);
      return copy ? [this.#leftAt(place, copy)] : [];
    });
  }

  /** The document is gone, and what any window had of it isn't for another one that gets its name. */
  clear(path: string) {
    for (const place of this.#places(path))
      if (!copyOf(this.#storage.getItem(place))?.isOffered) this.#storage.removeItem(place);
  }

  /**
   * What closed windows left, of one document or of all, isn't surely wanted any more, whatever version there is: it is offered, and not put
   * on by itself.
   */
  doubt(path?: string) {
    const start = path === undefined ? "unsaved " : startOf(path);
    for (const place of Object.keys(this.#storage).filter((name) => name.startsWith(start))) {
      const copy = copyOf(this.#storage.getItem(place));
      if (copy && !this.isOwn(place))
        this.#storage.setItem(place, JSON.stringify({ ...copy, isSent: true, isOffered: true }));
    }
  }

  #places(path: string) {
    return Object.keys(this.#storage).filter((place) => place.startsWith(startOf(path)));
  }
}

const newName = () => Array.from(crypto.getRandomValues(new Uint32Array(4)), (n) => n.toString(36)).join("");
const startOf = (path: string) => `unsaved ${path} `;

function copyOf(text: string | null): Copy | undefined {
  try {
    const copy = JSON.parse(text ?? "") as Partial<Copy> | null;
    const isCopy = typeof copy?.isSent === "boolean" && copy.parts?.every(({ at }) => Array.isArray(at));
    return isCopy ? (copy as Copy) : undefined;
  } catch {
    return undefined;
  }
}
