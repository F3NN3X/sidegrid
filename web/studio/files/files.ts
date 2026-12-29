import type {
  Alerts,
  Displays,
  Library,
  Piece,
  Scenes,
  Screen,
  Settings,
  Theme,
  ThemeChanges,
  Widget,
} from "../../formats/types.ts";
import { Doc, type Server, type State } from "./document.ts";
import type { Unsaved } from "./unsaved.ts";

/** What can be opened here. The connections aren't: they have secrets. */
export interface Kinds {
  settings: Settings;
  displays: Displays;
  alerts: Alerts;
  scenes: Scenes;
  library: Library;
  screens: Screen;
  widgets: Widget;
  pieces: Piece;
  /** The script beside a widget, by the id of that. */
  scripts: { text: string };
  themes: Theme;
  /** Its id is the package and the theme: `sidegrid/classic`. */
  changes: ThemeChanges;
}

/** Never kept in the browser: the displays have their keys' hashes, and the settings the programs that may be started, and how. */
const PRIVATE: (keyof Kinds)[] = ["displays", "settings"];

/** How long after a try the next one is when the window is about to close, in ms. */
const SOON = 200;

/** Every document that is open in this window, each once. One stays as long as somebody shows it, or it has something to save or undo. */
export class Files {
  readonly #open = new Map<string, Doc<never>>();
  readonly #server: Server;
  readonly #unsaved: Unsaved;

  constructor(way: Server, unsaved: Unsaved) {
    this.#server = way;
    this.#unsaved = unsaved;
  }

  /**
   * `without` is what is used when there is no file, as with a theme that nothing was changed in yet. `clashesOf` says what can't be
   * together in it, for undo.
   */
  open<K extends keyof Kinds>(
    kind: K,
    id?: string,
    without?: Kinds[K],
    clashesOf?: (doc: Kinds[K], among?: Kinds[K]) => string[],
  ): Doc<Kinds[K]> {
    const path = pathOf(kind, id);
    const found = this.#open.get(path) as Doc<Kinds[K]> | undefined;
    if (found) {
      if (clashesOf) found.clashesOf = clashesOf;
      return found;
    }
    const unsaved = PRIVATE.includes(kind) ? undefined : this.#unsaved;
    const opened: Doc<Kinds[K]> = new Doc<Kinds[K]>(this.#server, unsaved, path, without, (isUsed) => {
      const other = this.#open.get(path);
      if (isUsed && !other) this.#open.set(path, opened as unknown as Doc<never>);
      else if (!isUsed && other === (opened as unknown)) this.#open.delete(path);
    });
    if (clashesOf) opened.clashesOf = clashesOf;
    this.#open.set(path, opened as unknown as Doc<never>);
    return opened;
  }

  /** Saves what waits of this one, if it is open here. How it stands when that can't be done. */
  async save<K extends keyof Kinds>(kind: K, id?: string): Promise<State<Kinds[K]> | undefined> {
    const document = this.#open.get(pathOf(kind, id)) as Doc<Kinds[K]> | undefined;
    return !document || (await document.flush()) ? undefined : document.state();
  }

  /** A file was changed, by whoever: this is its version now, and none when it is gone. */
  told(kind: string, id?: string, version?: string) {
    const path = pathOf(kind, id);
    if (version === undefined) this.#unsaved.clear(path);
    this.#open.get(path)?.told(version);
  }

  /** A backup was put back: nothing of before is put on what is there now by itself. */
  restored() {
    this.#unsaved.doubt();
    this.again();
  }

  /** Nobody could tell for a while: all of them are read again. */
  again() {
    // No file ever has this version, so each looks which one it has.
    for (const document of this.#open.values()) document.told("?");
  }

  /** For when the window closes: saves what waits. Whether everything is saved then. */
  async flush(): Promise<boolean> {
    const all = await Promise.all([...this.#open.values()].map((document) => document.flush()));
    return all.every((isSaved) => isSaved);
  }

  /**
   * The same, and while the server is away, as when it starts again, what the browser may not keep is tried until it is there. Whoever
   * closes the window says how long that can take.
   */
  async lastSave(): Promise<void> {
    await this.flush();
    const isLeft = async (kind: keyof Kinds) => {
      const document = this.#open.get(kind);
      return document && !(await document.flush()) && ["gone", "waiting"].includes(document.state().is);
    };
    while ((await Promise.all(PRIVATE.map(isLeft))).some(Boolean)) await new Promise((done) => setTimeout(done, SOON));
  }
}

const pathOf = (kind: string, id?: string) => {
  if (id === undefined) return kind;
  const name = encodeURIComponent(id);
  return kind === "scripts" ? `widgets/${name}/script` : `${kind}/${name}`;
};
