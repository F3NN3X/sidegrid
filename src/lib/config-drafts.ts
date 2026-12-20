import { storageCopy } from "@/lib/canvas-store";
import { editsOf, type MissedSettings, type SettingsChange, type UnansweredSave } from "@/lib/dashboard-server";
import type { DashboardConfig } from "@/lib/layout";
import { canonical, withSettingsPatch } from "@/lib/settings-patch";
import { moveOldKeys } from "@/lib/stored-names";

// localStorage is scoped to the server origin. Never share a key between
// windows, even duplicated tabs (which start with cloned sessionStorage).
const prefix = "sidegrid:draft:v1:";

moveOldKeys(); // what an older version stored under its old name

export interface Draft {
  key: string;
  /** The hash of the server copy the draft was built on. */
  base: string | null;
  config: DashboardConfig;
  time: number;
  /**
   * The Settings revision the draft holds: every Settings change up to it is in the draft, those applied on top of `base`
   * included. With `base`, the server can tell at a save whether the changes since are all the draft lacks. Absent in a
   * draft an older Studio wrote, or one written before the window had a revision.
   */
  rev?: number | null;
  /** The Settings revision the copy `base` names was at. Other than `rev`, the draft took changes past it, or lacks some. */
  baseRev?: number | null;
  /** The latest save its window sent, when that had no answer (the draft's own content or what it was edited from): the
   * server may hold it instead of `base`. Stored under a key of its own (`noteSent`). */
  sent?: UnansweredSave;
  /** Found when the drafts are read, never stored: the server still keeps every Settings change since `rev` (`lineageOf`). */
  lineage?: boolean;
}

export function newDraftKey() {
  return prefix + crypto.getRandomValues(new Uint32Array(4)).join("-");
}

/** This window's unsaved copies by draft key, also when storage refused the draft: what they name is in use. */
const unsaved = new Map<string, DashboardConfig>();

/** The drafts storage had no room for: what is stored under their key, if anything, is an older edit. */
const unstored = new Set<string>();

// Beside the draft, not in it: it changes with each save sent, and a draft holds a whole config.
const sentKey = (key: string) => key.replace(prefix, "sidegrid:sent:v1:");

/**
 * Notes the latest save the window of draft `key` sent without an answer yet. Before it goes out: a window that finds the
 * draft would otherwise take an older save for the latest. Never beside an older draft than the one it was sent with:
 * that one would pass for an edit made after the save, and be restored over it.
 */
export function noteSent(key: string, sent: UnansweredSave | null): void {
  try {
    // (removed first: where storage refuses the new one, none is known rather than an older one)
    localStorage.removeItem(sentKey(key));
    if (sent && !unstored.has(key)) localStorage.setItem(sentKey(key), JSON.stringify(sent));
  } catch {
    // Without it the draft is matched by its base alone.
  }
}

export function writeDraft(
  key: string,
  base: string | null,
  config: DashboardConfig,
  rev: number | null = null,
  baseRev: number | null = null,
  sent: UnansweredSave | null = null
): boolean {
  unsaved.set(key, config);
  // (removed before the draft, stored after it: cut short anywhere, the two never disagree)
  noteSent(key, null);
  try {
    localStorage.setItem(key, JSON.stringify({ base, config, time: Date.now(), rev, baseRev }));
    unstored.delete(key);
  } catch {
    unstored.add(key);
    return false;
  }
  noteSent(key, sent);
  return true;
}

export function drafts(): Draft[] {
  const found: Draft[] = [];
  for (const key of Object.keys(localStorage)) {
    if (!key.startsWith(prefix)) continue;
    try {
      const record = JSON.parse(localStorage.getItem(key) ?? "null");
      const sent = JSON.parse(localStorage.getItem(sentKey(key)) ?? "null");
      if (Array.isArray(record?.config?.profiles) && typeof record.time === "number") found.push({ ...record, key, lineage: false, ...(sent && { sent }) });
    } catch {
      // Leave damaged entries intact without hiding other recoverable drafts.
    }
  }
  return found.sort((a, b) => b.time - a.time);
}

/** The text of this window's unsaved copies alone. */
export const ownDraftTexts = (): string => [...unsaved.values()].map((config) => JSON.stringify(config)).join("\n");

/**
 * The text of every unsaved copy this browser has: this window's, and every stored draft, damaged ones included. What it
 * names (an uploaded file) is in use. Throws when the drafts can't be read: what they name is unknown then.
 */
export function draftTexts(): string {
  const stored = typeof localStorage === "undefined" ? [] : Object.keys(localStorage).filter((key) => key.startsWith(prefix));
  return [ownDraftTexts(), ...stored.map((key) => localStorage.getItem(key))].join("\n");
}

// Only the editor that owns a key can unconditionally clear it. When
// recovering another window's draft, leave subsequent edits untouched.
export function clearDraft(key: string, snapshot?: Draft): boolean {
  if (!snapshot) unsaved.delete(key);
  try {
    if (snapshot) {
      const current = JSON.parse(localStorage.getItem(key) ?? "null");
      if (current?.time !== snapshot.time || JSON.stringify(current.config) !== JSON.stringify(snapshot.config)) return true;
    }
    localStorage.removeItem(key);
    localStorage.removeItem(sentKey(key));
    return true;
  } catch {
    return false;
  }
}

/**
 * The drafts still holding something `server` (the copy just read) lacks. A draft whose content the server copy already
 * holds (its save landed, but the window closed before the answer) is removed instead of being offered: there is
 * nothing in it to restore or export.
 */
export function settleDrafts(found: Draft[], server: DashboardConfig): Draft[] {
  const saved = canonical(server);
  return found.filter((draft) => !(canonical(draft.config) === saved && clearDraft(draft.key, draft)));
}

/**
 * Whether the draft holds exactly the Settings its own base does, so that a server copy with that hash has nothing the
 * draft lacks, whatever its revisions are now (a restart renumbers them). The hash alone does not say so: a save can be
 * stored with Settings changes the editor did not have, and a setting changed and changed back gives the same bytes over
 * a draft that took only the first change. A draft that names no revisions is only known to when it was built on an empty
 * server.
 */
export function holdsItsBase(draft: Pick<Draft, "base" | "rev" | "baseRev">): boolean {
  if (draft.base === "empty") return true;
  return typeof draft.rev === "number" && draft.rev === draft.baseRev;
}

/** Whether `draft` can be restored over the server copy whose hash is `base`: as it is, or through its lineage. */
export function restorable(draft: Draft, base: string | undefined): boolean {
  return !!base && !!draft.base && ((draft.base === base && holdsItsBase(draft)) || draft.lineage === true);
}

/**
 * Whether `draft`, which the server copy whose hash is `base` may hold Settings changes beyond, may be offered for restore
 * through the changes made since it: it names its base and revision, and the server still keeps every change after that
 * revision (`settingsSince`: the server's feed, whose `complete` says so; after a restart or past what it keeps, it does
 * not). The save itself is still the server's to accept: it applies those changes again, or refuses the draft (412) when
 * its base is not where they started, as after another editor's save.
 */
export async function lineageOf(draft: Draft, base: string, settingsSince: (rev: number) => Promise<{ complete: boolean }>): Promise<boolean> {
  if (!draft.base || (draft.base === base && holdsItsBase(draft)) || typeof draft.rev !== "number" || !Number.isFinite(draft.rev)) return false;
  return settingsSince(draft.rev).then(
    (feed) => feed.complete,
    () => false
  );
}

// This browser's saves, whichever window's. Only for what is offered and said: no save is accepted for what stands here.
const savedKey = "sidegrid:saved:v1";

interface OwnSaves {
  /** The last one the server took: the base it left and the Settings revision it holds. A whole save ends every older
   * copy's history, which the feed alone doesn't say. */
  base?: string;
  rev?: number | null;
  /** The latest one sent since, without an answer. */
  sent?: Pick<UnansweredSave, "edits" | "more">;
}

function noteOwn(saves: OwnSaves): void {
  try {
    localStorage.setItem(savedKey, JSON.stringify(saves));
  } catch {
    // Storage is full: a draft they have gone past is offered, and the server refuses it.
  }
}

export const noteSaved = (base: string, rev: number | null = null): void => noteOwn({ base, rev });

export function noteSending(save: UnansweredSave | null): void {
  const own = lastSaved();
  const more = save?.more || (!!own?.sent && (own.sent.more || own.sent.edits !== save?.edits));
  if (save) noteOwn({ ...own, sent: { edits: save.edits, ...(more && { more }) } });
}

function lastSaved(): OwnSaves | null {
  try {
    return JSON.parse(localStorage.getItem(savedKey) ?? "null");
  } catch {
    return null;
  }
}

/**
 * Whether the Settings changes in `patches` lead from one of `starts` to the copy `base` names, past every copy this
 * browser saved whole at `saved` or before.
 */
function leadsTo(base: string, starts: (string | null | undefined)[], patches: readonly SettingsChange[], saved: number | null | undefined): boolean {
  return starts.some((start) => {
    let at = start;
    return patches.some((p) => {
      if (p.rev > (saved ?? -Infinity) && p.from && p.from === at) at = p.to;
      return at === base;
    });
  });
}

/**
 * What is left to offer of `found` over the server copy just read; undefined when nothing is, and the draft is removed:
 * that copy is the draft with only Settings changes made since (its save landed, its window closed before the answer). A
 * draft edited after a save that landed the same way is built on that save, so on this copy. One that a save of this
 * browser has gone past, or may have (several went out it heard nothing of, or the copy is the one it sent with other
 * Settings), is offered only when the changes since lead to this copy: the server would refuse it. If it is refused all
 * the same, no one is blamed (`more`).
 */
export async function weighDraft(
  found: Draft,
  server: { config: DashboardConfig; base: string },
  settingsSince: (rev: number) => Promise<Pick<MissedSettings, "complete" | "patches">>
): Promise<Draft | undefined> {
  const { sent } = found;
  const draft = sent?.base && sent.base === server.base ? { ...found, base: server.base, baseRev: sent.rev } : found;
  // (the server's copy holds its canvases by reference, as they were sent)
  const own = lastSaved();
  const edits = sent || own?.sent ? await editsOf(storageCopy(server.config)) : undefined;
  let ours = [sent, own?.sent].some((save) => save && (save.more || !save.edits || save.edits === edits));
  let saved = false;
  let passed = false;
  const lineage = await lineageOf(draft, server.base, async (rev) => {
    // From the oldest copy the draft may be built on, so the changes made on that one are here too.
    const { complete, patches } = await settingsSince(Math.min(...[rev, draft.baseRev, sent?.rev].filter((r) => typeof r === "number" && r >= 0) as number[]));
    const since = patches.filter((p) => p.rev > rev);
    saved = complete && canonical(since.reduce((c, p) => withSettingsPatch(c, p.patch), draft.config)) === canonical(server.config);
    ours ||= !!own?.base && (own.base === server.base || patches.some((p) => p.from === own.base));
    passed = ours && draft.base !== server.base && !leadsTo(server.base, [draft.base, sent?.base], patches, own?.rev);
    return { complete };
  });
  return saved && clearDraft(found.key, found) ? undefined : { ...draft, lineage: lineage && !passed, ...(ours && { sent: { rev: found.rev ?? null, ...sent, more: true } }) };
}
