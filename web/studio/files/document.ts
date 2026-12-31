import type { WireError, WireFinding, WireSaved } from "../../formats/types.ts";
import type * as server from "../server.ts";
import { back, diff, holds, type Part, put, same } from "./parts.ts";
import type { Copy, Left, Unsaved } from "./unsaved.ts";

/** The way to the server that a document needs. */
export type Server = Pick<typeof server, "ask" | "onServer">;

/**
 * A change: the document with it in, as a copy. It finds its place by id and says undefined when that isn't there any more. It can be
 * done again on a newer file, so it looks at nothing but the document it is given.
 */
export type Change<T> = (doc: T) => T | undefined;

export interface How {
  /** Changes with the same name, right after each other, are one step to undo: a slider, or typing in one field. */
  as?: string;
  /** It is typed: it is saved after a moment without another one. */
  isTyped?: boolean;
  /** Something without an id goes from one place to another: it is undone whole or not at all. */
  isWhole?: boolean;
}

/** A change that was made, for whoever has to see first whether it can stay. */
export interface Made {
  /** Saves the document without waiting for more. Whether everything in it is saved then. */
  save: () => Promise<boolean>;
  /** Undoes this one change as if it had never been, whatever came after it. When it made no difference, or is undone, nothing happens. */
  takeBack: () => void;
}

/**
 * `late`: saved, and the displays don't have it yet. `refused`: the checker finds errors, and it is only here until it is right.
 * `waiting`: the server can't write it now.
 */
export type Is = "reading" | "saved" | "saving" | "late" | "refused" | "waiting" | "gone" | "missing" | "broken";

export interface State<T> {
  /** As it is here, saved or not. Undefined until it is read. */
  doc?: T;
  is: Is;
  /** Why, in the server's words. */
  why?: string;
  /** What the checker says about it as it was last sent. */
  findings: WireFinding[];
  /** The document as it was sent then, when there are any: they say a place by its number in this one. */
  checked?: T;
  /**
   * What the user can be told, a new one each time. `changed`: somebody else changed it, and that is shown now. `left`: something
   * wasn't undone or put back, because somebody else changed it. `dropped`: a change is gone, with the place it was for.
   * `moved`: what was undone or put back lies elsewhere, because its place was taken. `kept`: some unsaved work couldn't be put back,
   * and stays where it was kept.
   */
  said?: { about: "changed" | "left" | "dropped" | "moved" | "old" | "kept" | "copy"; text: string };
  /** There is unsaved work of a closed window, of a deleted file with this name, or from before a backup was put back, and it can't be told whether it is still wanted: `takeOld` or `dropOld`. */
  hasOld: boolean;
  canUndo: boolean;
  canRedo: boolean;
}

type About = NonNullable<State<unknown>["said"]>["about"];
type Trouble = { is: Is; why?: string };

const SAY: Record<About, string> = {
  changed: "Updated elsewhere. You're viewing the latest version.",
  left: "Another edit took priority. Your change wasn't applied.",
  moved: "The original position was taken. Check the restored item's position and move it if needed.",
  dropped: "The item was removed elsewhere. Your edit was lost.",
  old: "Unsaved changes found. Review them before restoring because they may be out of date.",
  kept: "Some changes couldn't be restored because this was changed elsewhere or by an update. They're kept until you discard them.",
  copy: "The file changed during saving. A copy of the manual edits is in state/replaced in the data folder.",
};

/** What one change made different. */
interface Step {
  parts: Part[];
  isWhole?: boolean;
  /** Steps with the same number are undone together. */
  group: number;
  /** What clashed before it: that can come back with it. */
  had: string[];
}

interface Answer {
  status: number;
  version?: string;
  /** Which backup was put back last. Null: none ever was. */
  restored?: string | null;
  body?: unknown;
}

/** The file, and what is used when there is none. */
interface File<T> {
  doc: T;
  version?: string;
}

/** With it the server says which backup was put back last, and refuses what was made before that (http/files.rs). */
export const RESTORED = "sidegrid-restored";
export const STEPS = 100;
const TYPING = 300;
/** After this long without another one, the next is a step of its own. */
export const APART = 1000;
const AGAIN = 2000;
/** The server itself waits up to ten seconds for a folder that another program holds. */
const LIMIT = 15_000;

/**
 * One document that is open: as it was last read or saved, and what was changed since. It saves by itself, one save at a time.
 *
 * Known, and left: after a lost answer, what somebody else changed in the same place meanwhile can be overwritten. What is undone while
 * the server is away, before the window closes, can still have been saved. A save of more than 15 seconds shows "gone". A file that is
 * deleted and made again with the same content, unseen, counts as the same one.
 */
export class Doc<T extends object> {
  readonly #server: Server;
  readonly #unsaved: Unsaved | undefined;
  readonly #path: string;
  readonly #without: T | undefined;
  /**
   * What can't be together in it, a name for each: set by who opens it. Undone or put back is only what makes no new one, as somebody else
   * can have put something there meanwhile. With `among` only between what is in that one too: what was deleted has to come back, wherever.
   */
  clashesOf: (doc: T, among?: T) => string[] = () => [];
  /** Where something would clash that wasn't in `before`: the document with that in another place, if there is one. */
  comesBack: (doc: T, before: T) => T = (doc) => doc;
  readonly #listeners = new Set<() => void>();
  readonly #uses: (isUsed: boolean) => void;
  /** Stops hearing of the server. Undefined once it is let go. */
  #off: (() => void) | undefined;
  /** Until the last one that listened has left. Nothing is asked for it then, unless something isn't saved. */
  #isUsed = true;

  #saved: File<T> | undefined;
  #now: T | undefined;
  /** Not saved yet, in order. Only here is a change kept: one that takes steps back holds those. */
  #pending: { change: Change<T>; step: Step }[] = [];
  #done: Step[] = [];
  #undone: Step[] = [];
  #group = 0;
  #last = { as: "", at: 0 };
  /** What closed windows left, or what a deleted file had here, and nobody knows whether it is still wanted. */
  #old: Left[] = [];

  /**
   * What is on its way: the first so many of what is pending. When no answer came (`isLost`) it can be in the file, or come there yet. So
   * it is sent again as it was, and nothing else, until an answer tells. One that says it can't be done now (`isAnswered`) settles it too,
   * when the file is still the same after it.
   */
  #sent: { doc: T; count: number; isLost: boolean; isAnswered?: boolean } | undefined;
  /** The file has to be read before anything is saved. */
  #isOld = false;
  /** The last save was refused as made from another file, and nothing new was read since. */
  #isStale = false;
  #told: { version?: string } | undefined;
  /** The backup that was put back last, as far as this one knows. */
  #restored = "";
  /** It was deleted, also when there is a new one by now. */
  #isDeleted = false;
  /** When it is saved at the earliest. */
  #due = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #running: Promise<void> | undefined;
  #hasMore = false;

  /** Why the file can't be read or written now. */
  #away: Trouble | undefined = { is: "reading" };
  /** The server refused it as it is, so it isn't sent again until something changes. */
  #refused: Trouble | undefined;
  /** With when it is asked again. */
  #late: (Trouble & { at: number }) | undefined;
  #findings: WireFinding[] = [];
  #checked: T | undefined;
  #said: State<T>["said"];
  #state: State<T>;

  /**
   * Without `unsaved` nothing of it is kept in the browser. `without` is what is used when there is no file. `uses` is called when nobody
   * uses it any more and there is nothing in it to save or to undo, and when somebody does again.
   */
  constructor(way: Server, unsaved: Unsaved | undefined, path: string, without?: T, uses = (_isUsed: boolean) => {}) {
    this.#server = way;
    this.#unsaved = unsaved;
    this.#path = path;
    this.#without = without;
    this.#uses = uses;
    this.#state = this.#look();
    this.#hear();
  }

  #hear() {
    // Again when it was gone: what happened meanwhile nobody told.
    this.#off = this.#server.onServer(() => {
      this.#isOld = true;
      void this.#run();
    });
  }

  readonly state = () => this.#state;

  /** Whether something in it isn't saved yet. */
  readonly isUnsaved = () => this.#pending.length > 0;

  readonly listen = (call: () => void) => {
    this.#listeners.add(call);
    if (!this.#isUsed) {
      this.#isUsed = true;
      if (!this.#off) {
        this.#uses(true);
        this.#hear();
      }
      void this.#run();
    }
    return () => {
      this.#listeners.delete(call);
      this.#isUsed = this.#listeners.size > 0;
      // React can come back in the same moment.
      queueMicrotask(() => this.#leave());
    };
  };

  #leave() {
    const has = [this.#pending, this.#done, this.#undone, this.#old].some(({ length }) => length > 0);
    if (this.#isUsed || this.#running || has || !this.#off) return;
    this.#off();
    this.#off = undefined;
    this.#isOld = true;
    this.#uses(false);
  }

  /** Changes it here at once, and saves it. */
  change(change: Change<T>, { as = "", isTyped = false, isWhole }: How = {}): Made {
    const at = Date.now();
    const goesOn = as !== "" && as === this.#last.as && at - this.#last.at < APART;
    this.#last = { as, at };
    if (!goesOn) this.#group += 1;
    const step = this.#do(change, this.#done, isWhole);
    if (step) {
      this.#undone = [];
      this.#due = isTyped ? at + TYPING : 0;
      this.#go();
    }
    return { save: () => this.flush(), takeBack: () => step && this.#takeBack(step) };
  }

  undo() {
    this.#turn(this.#done, this.#undone);
  }

  #takeBack(step: Step) {
    const at = this.#done.indexOf(step);
    if (at < 0) return;
    this.#done.splice(at, 1);
    this.#last.as = "";
    // Its parts are looked at only then: they are others once the file was read again. And nothing is kept to undo this.
    this.#do((doc) => this.#put(back(step.parts), doc, true, step.isWhole), []);
    this.#due = 0;
    this.#go();
  }

  redo() {
    this.#turn(this.#undone, this.#done);
  }

  /** What `undo` or `redo` would make of it now. Undefined: there is nothing to do so with. */
  wouldBe(way: "undo" | "redo"): T | undefined {
    const from = way === "undo" ? this.#done : this.#undone;
    const steps = lastOf(from).toReversed();
    return this.#now && steps.length > 0 ? this.#turned(steps, this.#now).doc : undefined;
  }

  /** The file has this version now, and none when it is gone. */
  told(version?: string) {
    this.#told = { version };
    if (version === undefined && !this.#without) this.#isDeleted = true;
    void this.#run();
  }

  /**
   * Puts on what was left, as far as nobody changed it since. Each is a step to undo. What another window took or dropped is gone. One of
   * which something was left out is still kept: it is nowhere else.
   */
  takeOld() {
    if (!this.#now) return;
    const old = this.#old.splice(0).filter(({ isThere }) => isThere());
    this.#old = old.filter((copy) => !this.#putOn(copy));
    if (this.#old.length > 0) this.#say("kept");
    this.#go();
    for (const copy of old) if (!this.#old.includes(copy)) copy.forget();
  }

  dropOld() {
    for (const { forget } of this.#old.splice(0)) forget();
    this.#tell();
  }

  /** Whether all of it is in the document then. */
  #putOn({ parts, isWhole }: Copy): boolean {
    const { hasOthers, hasGone } = put(parts, this.#now, true, isWhole);
    this.#group += 1;
    this.#do((doc) => this.#put(parts, doc, true, isWhole), this.#done, isWhole);
    return !hasOthers && !hasGone;
  }

  /** The version of the file that is known here, as its ETag has it. None: there is no file, or nobody knows. */
  version(): string | undefined {
    return this.#saved?.version;
  }

  /** Saves what waits, without waiting for more. Whether everything is saved then. */
  async flush(): Promise<boolean> {
    this.#due = 0;
    await this.#run();
    return this.#pending.length === 0;
  }

  /** The step it was. Undefined: it changed nothing. */
  #do(change: Change<T>, steps: Step[], isWhole?: boolean): Step | undefined {
    const before = this.#now;
    const next = before && change(before);
    const parts = next ? diff(before, next) : [];
    if (!before || parts.length === 0) return undefined;
    this.#now = next;
    const step: Step = { parts, group: this.#group, had: this.clashesOf(before), isWhole };
    this.#pending.push({ change, step });
    steps.push(step);
    const [oldest] = steps;
    if (new Set(steps.map(({ group }) => group)).size > STEPS)
      steps.splice(0, steps.filter(({ group }) => group === oldest?.group).length);
    return step;
  }

  /** Takes the last steps back. That is a change too, and its own step goes to the other list. */
  #turn(from: Step[], to: Step[]) {
    const steps = from.splice(from.length - lastOf(from).length).reverse();
    if (steps.length === 0) return;
    this.#last.as = "";
    this.#group += 1;
    this.#do(
      (doc) => {
        const { doc: now, said } = this.#turned(steps, doc);
        if (said) this.#say(said);
        return now;
      },
      to,
      steps.some(({ isWhole }) => isWhole),
    );
    this.#due = 0;
    this.#go();
  }

  /** The document with these taken back, the last one first, and what has to be said of that. */
  #turned(steps: readonly Step[], doc: T): { doc: T; said?: About } {
    let now = doc;
    let said: About | undefined;
    for (const { parts, isWhole } of steps) {
      const done = put(back(parts), now, true, isWhole);
      if (done.hasGone) said = "dropped";
      if (done.hasOthers) said = "left";
      now = done.doc;
    }
    const known = [...this.clashesOf(doc), ...steps.flatMap(({ had }) => had)];
    const isFine = (one: T) => this.clashesOf(one, doc).every((two) => known.includes(two));
    if (isFine(now)) return { doc: now, said };
    const elsewhere = this.comesBack(now, doc);
    return isFine(elsewhere) ? { doc: elsewhere, said: said ?? "moved" } : { doc, said: "left" };
  }

  #put(parts: Part[], doc: T, careful: boolean, isWhole?: boolean): T {
    const done = put(parts, doc, careful, isWhole);
    if (done.hasGone) this.#say("dropped");
    if (done.hasOthers) this.#say("left");
    return done.doc;
  }

  /** Something is another way than before. */
  #go() {
    this.#refused = undefined;
    this.#keep();
    void this.#run();
    this.#tell();
  }

  #copy(): Copy | undefined {
    const parts = this.#pending.length > 0 ? diff(this.#saved?.doc, this.#now) : [];
    const isWhole = this.#pending.some(({ step }) => step.isWhole) || undefined;
    return parts.length > 0
      ? { from: this.#saved?.version, isSent: this.#sent !== undefined, parts, ...(isWhole && { isWhole }) }
      : undefined;
  }

  #keep() {
    this.#unsaved?.keep(this.#path, this.#copy());
  }

  #say(about: About) {
    this.#said = { about, text: SAY[about] };
  }

  #find(findings: WireFinding[] = [], checked?: T) {
    this.#checked = findings.length > 0 ? checked : undefined;
    if (!same(findings, this.#findings)) this.#findings = findings;
  }

  #look(): State<T> {
    const saved: Trouble = this.#pending.length > 0 ? { is: "saving" } : (this.#late ?? { is: "saved" });
    const { is, why } = this.#away ?? this.#refused ?? saved;
    return {
      is,
      why,
      doc: this.#now,
      findings: this.#findings,
      checked: this.#checked,
      said: this.#said,
      hasOld: this.#now !== undefined && this.#old.length > 0,
      canUndo: this.#done.length > 0,
      canRedo: this.#undone.length > 0,
    };
  }

  /** Only when something is different. */
  #tell() {
    const [old, now] = [this.#state, this.#look()];
    if ((Object.keys(now) as (keyof State<T>)[]).every((name) => now[name] === old[name])) return;
    this.#state = now;
    for (const call of this.#listeners) call();
  }

  /** Reads and saves until there is nothing to do, or it has to wait. */
  #run(): Promise<void> {
    this.#hasMore = true;
    this.#running ??= this.#loop();
    return this.#running;
  }

  async #loop() {
    try {
      while (this.#hasMore) {
        this.#hasMore = false;
        while (await this.#next()) this.#tell();
      }
    } finally {
      this.#running = undefined;
    }
    this.#tell();
    this.#leave();
  }

  /** Does the next thing. Whether there can be more. */
  async #next(): Promise<boolean> {
    clearTimeout(this.#timer);
    if (!this.#isUsed && this.#pending.length === 0) return false;
    if (this.#isDeleted) this.#clear();
    if (this.#told && this.#told.version !== this.#saved?.version) this.#isOld = true;
    this.#told = undefined;
    if (this.#isOld) return this.#read();
    if (!this.#saved) return false;
    if (this.#sent) return this.#save(this.#saved);
    if (this.#pending.length === 0 || same(this.#now, this.#saved.doc)) return this.#rest(this.#saved);
    const wait = this.#due - Date.now();
    if (!this.#refused && wait <= 0) return this.#save(this.#saved);
    this.#away = undefined;
    if (!this.#refused) this.#later(wait);
    return false;
  }

  #later(wait: number) {
    this.#timer = setTimeout(() => void this.#run(), wait);
  }

  /** Nothing is left to save. */
  async #rest(saved: File<T>): Promise<boolean> {
    if (this.#pending.length > 0) this.#find();
    this.#pending = [];
    this.#away = undefined;
    this.#refused = undefined;
    this.#keep();
    if (!this.#late) return false;
    // Saved again as it is, the server answers whether the displays have it now.
    const wait = this.#late.at - Date.now();
    if (wait <= 0) return this.#save(saved);
    this.#later(wait);
    return false;
  }

  /** Asks the server. Undefined when no whole answer came. */
  async #ask(method: string, body?: unknown, headers?: HeadersInit): Promise<Answer | undefined> {
    const stop = new AbortController();
    const limit = setTimeout(() => stop.abort(), LIMIT);
    try {
      const sent = body === undefined ? undefined : JSON.stringify(body);
      const how = { method, headers, body: sent, signal: stop.signal };
      const answer = await this.#server.ask(`/api/files/${this.#path}`, how);
      const text = await answer.text();
      const version = answer.headers.get("etag")?.replaceAll('"', "");
      const restored = answer.headers.get(RESTORED);
      return { status: answer.status, version, restored, body: text ? JSON.parse(text) : undefined };
    } catch {
      return undefined;
    } finally {
      clearTimeout(limit);
    }
  }

  /** The server is gone, or is another one now and this page has no token for it yet, or it can't do it now. It is tried again. */
  #isAway(answer: Answer | undefined): boolean {
    if (answer && answer.status !== 401 && answer.status < 500) return false;
    this.#away = answer && answer.status >= 500 ? { is: "waiting", why: whyOf(answer) } : { is: "gone" };
    this.#isOld = true;
    this.#later(AGAIN);
    return true;
  }

  async #read(): Promise<boolean> {
    this.#isOld = false;
    const answer = await this.#ask("GET");
    if (this.#isAway(answer)) return false;
    const isThere = answer?.status === 200;
    const restored = answer?.restored;
    // A file that can't be read isn't what was put back: that is told apart when it can be.
    const isRead = isThere || answer?.status === 404;
    const isRestored = isRead && typeof restored === "string" && restored !== this.#restored;
    if (isRestored) this.#restored = restored;
    if (!isThere && !(answer?.status === 404 && this.#without)) {
      const isMissing = answer?.status === 404;
      if (isMissing) {
        // What the backup doesn't have can come back with another one, and what closed windows left is kept for that too.
        this.#clear(isRestored);
        if (isRestored) this.#unsaved?.doubt(this.#path);
        else this.#unsaved?.clear(this.#path);
      }
      this.#away = { is: isMissing ? "missing" : "broken", why: answer && whyOf(answer) };
      this.#isOld = true;
      return false;
    }
    const found = { doc: (isThere ? answer?.body : this.#without) as T, version: answer?.version };
    if (isRestored || found.version !== this.#saved?.version) this.#isStale = false;
    if (!this.#saved) await this.#start(found);
    else if (isRestored) this.#replace(found);
    else if (found.version !== this.#saved.version) this.#renew(found, this.#saved);
    else if (this.#sent?.isAnswered) this.#sent = undefined;
    this.#keep();
    return true;
  }

  /** The file was deleted. A new one with its name gets nothing of it by itself: what wasn't saved is offered. */
  #clear(isRestored = false) {
    const copy = this.#copy();
    this.#old = this.#old.filter(({ isThere }) => isThere());
    if (copy) this.#offer(copy, isRestored);
    this.#saved = this.#now = this.#sent = this.#refused = this.#late = undefined;
    [this.#pending, this.#done, this.#undone] = [[], [], []];
    this.#find();
    this.#away = { is: "reading" };
    this.#isDeleted = false;
    this.#isOld = true;
    this.#keep();
  }

  /** With `isKept` it is there too when the page is loaded again. */
  #offer(copy: Copy, isKept: boolean) {
    const kept = isKept ? this.#unsaved?.offer(this.#path, copy) : undefined;
    this.#old.push(kept ?? { ...copy, isThere: () => true, forget: () => {} });
  }

  /** A backup was put back. What wasn't saved was made for what was there before, so it is offered and not put on it. */
  #replace(found: File<T>) {
    const before = this.#now;
    const copy = this.#copy();
    // Of what the browser may not keep nothing is offered later either.
    if (copy && this.#unsaved && !holds(found.doc, copy.parts)) {
      this.#offer(copy, true);
      this.#say("old");
    } else if (!same(before, found.doc)) this.#say("changed");
    [this.#pending, this.#done, this.#undone] = [[], [], []];
    this.#sent = this.#refused = this.#late = undefined;
    this.#saved = found;
    this.#now = found.doc;
    this.#find();
  }

  /** Read for the first time: with what a window that was closed didn't get saved, where that is surely still wanted. */
  async #start(found: File<T>) {
    const left = (await this.#unsaved?.left(this.#path)) ?? [];
    this.#saved = found;
    this.#now = found.doc;
    for (const copy of left) {
      if (this.#old.some(({ place }) => place === copy.place)) continue;
      const isIn = holds(found.doc, copy.parts);
      if (!isIn && (copy.isSent || copy.from !== found.version)) {
        this.#old.push(copy);
        continue;
      }
      if (!isIn) this.#putOn(copy);
      this.#keep();
      copy.forget();
    }
    if (this.#old.length > 0) this.#say("old");
    this.#unsaved?.whenClosed(this.#path, (late) => this.#comesLate(late));
  }

  /** What a window left that still seemed open at the start. Something can have been done here since, so it is only offered. */
  #comesLate(late: Left[]) {
    const saved = this.#saved;
    if (!saved || !this.#isUsed) return;
    const isNew = ({ place, parts }: Left) => !this.#old.some((old) => old.place === place) && !holds(saved.doc, parts);
    const left = late.filter(isNew);
    if (left.length === 0) return;
    this.#old.push(...left);
    this.#say("old");
    this.#tell();
  }

  /** The file is another one: what isn't saved is done again on it. */
  #renew(found: File<T>, old: File<T>, isQuiet = false) {
    if (this.#sent) {
      const { doc, count } = this.#sent;
      if (holds(found.doc, diff(old.doc, doc))) this.#pending.splice(0, count);
      // Perhaps it was saved and changed again. Only what sets a place to what it was set to can be done twice.
      else
        for (const one of this.#pending.slice(0, count)) {
          const { parts, isWhole } = one.step;
          one.change = (now) => this.#put(parts, now, false, isWhole);
        }
    }
    this.#sent = undefined;
    const before = this.#now;
    this.#saved = found;
    this.#now = found.doc;
    const said = this.#said;
    this.#pending = this.#pending.filter(({ change, step }) => {
      const next = this.#again(change);
      if (!next) this.#say("dropped");
      step.parts = next ? diff(this.#now, next) : [];
      step.had = this.clashesOf(this.#now as T);
      this.#now = next ?? this.#now;
      return step.parts.length > 0;
    });
    this.#done = this.#done.filter(({ parts }) => parts.length > 0);
    this.#undone = this.#undone.filter(({ parts }) => parts.length > 0);
    // What was changed in a theme goes with it, and that it is gone is seen.
    if (!isQuiet && this.#said === said && found.version !== undefined && !same(before, this.#now))
      this.#say("changed");
    this.#refused = undefined;
    this.#late = undefined;
  }

  #again(change: Change<T>): T | undefined {
    try {
      return change(this.#now as T);
    } catch {
      // It counted on something that isn't there any more.
      return undefined;
    }
  }

  async #save({ version }: File<T>): Promise<boolean> {
    this.#sent ??= { doc: this.#now as T, count: this.#pending.length, isLost: false };
    const { doc, count, isLost } = this.#sent;
    this.#keep();
    const from: HeadersInit = version === undefined ? { "If-None-Match": "*" } : { "If-Match": `"${version}"` };
    const headers = { "content-type": "application/json", [RESTORED]: this.#restored, ...from };
    const answer = await this.#ask("PUT", doc, headers);
    const { error } = (answer?.body ?? {}) as Partial<WireError>;
    if (error?.code === "no-theme") {
      // What it was made for is gone. Another theme with its name gets nothing of it, also not from the next window.
      this.#clear(true);
      return true;
    }
    const isLate = error?.code === "late";
    const isAway = !isLate && this.#isAway(answer);
    const isStale = error?.code === "stale" || answer?.status === 404;
    if (isStale) this.#isOld = true;
    // These say nothing about one that was sent before and is lost. The file does, once it is another one.
    const isOpen = !answer || (isLost && (isAway || isStale));
    this.#sent = isOpen ? { doc, count, isLost: true, isAnswered: answer !== undefined } : undefined;
    if (isStale && this.#isStale) {
      // Refused again, and there was nothing new to read in between: it would go on like that without a pause.
      this.#away = { is: "waiting", why: error?.say };
      this.#later(AGAIN);
      this.#keep();
      return false;
    }
    this.#isStale = isStale;
    if (!isAway && !isStale) {
      this.#away = undefined;
      if (error && !isLate) this.#refuse(error, doc, count);
      else this.#hasSaved(doc, count, error, answer?.body as WireSaved);
    }
    this.#keep();
    return !isAway;
  }

  #refuse({ say, findings }: WireError["error"], doc: T, count: number) {
    this.#late = undefined;
    this.#find(findings, doc);
    // What came meanwhile can have put it right.
    if (count > 0 && this.#pending.length === count) this.#refused = { is: "refused", why: say };
  }

  #hasSaved(doc: T, count: number, late: WireError["error"] | undefined, saved: WireSaved) {
    this.#saved = { doc, version: late ? late.version : saved.version };
    this.#pending.splice(0, count);
    this.#late = late && { is: "late", why: late.say, at: Date.now() + AGAIN };
    this.#find(late ? [] : saved.findings, doc);
    if (!late && saved.copy) this.#say("copy");
    // It had names from before an update, and goes on with those of now.
    if (!late && saved.doc) this.#renew({ doc: saved.doc as T, version: saved.version }, this.#saved, true);
  }
}

/** The steps that are taken back together next, in their order. */
const lastOf = (steps: readonly Step[]) => {
  const last = steps.at(-1);
  return last ? steps.slice(steps.findIndex(({ group }) => group === last.group)) : [];
};

const whyOf = ({ body }: Answer) => (body as Partial<WireError> | undefined)?.error?.say;
