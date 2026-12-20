import { moveOldKeys } from "@/lib/stored-names";
import { FINDING_KINDS, type Finding, type FindingKind } from "@/qa/engine";

/**
 * Check all's run history, kept in the browser (`localStorage`): a summary per finished run (its config, its totals and, per widget, a
 * count per kind and the ids of what it found), so a later run can be compared with one by finding id. No server holds it. Pure but for
 * `createRunsStore`, which takes the storage.
 */

/** The storage key; its `v1` goes up when the shape changes (an older one is read as none). */
export const RUNS_KEY = "sidegrid.qa.runs.v1";

moveOldKeys(); // what an older version stored under its old name
/** A run is kept this long (the baseline stays until another is set). */
export const RUNS_MAX_AGE_MS = 30 * 24 * 3_600_000;
/** What the history may take of the browser's storage (about 5 MB in all, shared with the page's other keys): the oldest runs go first. */
export const RUNS_MAX_BYTES = 1_000_000;

/** Counts per kind; a kind with none is left out. */
export type RunCounts = Partial<Record<FindingKind, number>>;

/** A widget's row in a run: its worst mark. `clean`: checked, nothing open. */
export type RunStatus = "issues" | "flags" | "unsettled" | "clean";

export interface RunWidget {
  /** Its default size, `4x2`; "": none. */
  size: string;
  status: RunStatus;
  c: RunCounts;
  /** The ids of its open findings (notes and accepted ones are not here), what a comparison reads. */
  ids: string[];
}

export interface RunConfig {
  /** `1920x1080/12x6`, as the URL writes it. */
  panel: string;
  /** "": the sizes that suit the panel; `classic`; or the spans asked for, `2x1,3x1`. */
  spans: string;
  look: string;
  variant: string;
  data: string;
  build: string;
}

export interface RunTotals {
  widgets: number;
  frames: number;
  /** Overflow and bleed findings; `withIssues`: the widgets that have any. */
  issues: number;
  withIssues: number;
  flags: number;
  empty: number;
  unsettled: number;
  /** The four looks reads together. */
  looks: number;
  notes: number;
  durationMs: number;
}

export interface Run {
  id: string;
  /** When it ended, ms. */
  at: number;
  /** A run cancelled: how far it got, in percent. */
  cancelled?: number;
  config: RunConfig;
  totals: RunTotals;
  widgets: Record<string, RunWidget>;
}

export interface RunsState {
  runs: Run[];
  /** The run compared against by default; "": none. */
  baseline: string;
}

export const EMPTY_RUNS: RunsState = { runs: [], baseline: "" };

const LOOKS: readonly FindingKind[] = ["truncated", "tiny", "wasted", "stacked"];
const ISSUES: readonly FindingKind[] = ["overflow", "bleed"];

/** What a finding counts as in a run: open, not accepted. */
const counted = (f: Pick<Finding, "status" | "accepted">) => f.status !== "fixed" && !f.accepted;

const sum = (c: RunCounts, kinds: readonly FindingKind[]) => kinds.reduce((n, k) => n + (c[k] ?? 0), 0);

/** A widget's worst mark: an issue, then a flag, an empty state or a looks read, then a frame read before it settled; else clean. */
export function statusOf(c: RunCounts): RunStatus {
  if (sum(c, ISSUES)) return "issues";
  if (sum(c, ["flag", "empty", ...LOOKS])) return "flags";
  return c.unsettled ? "unsettled" : "clean";
}

export interface RunInput {
  at: number;
  startedAt: number;
  /** 0 to 100 when the run was cancelled. */
  cancelled?: number;
  config: RunConfig;
  frames: number;
  /** The widgets the run covered, with their default sizes. */
  widgets: readonly { id: string; size: string }[];
  /** Everything the run found: the checks', the looks reads and the notes. */
  findings: readonly Finding[];
}

/** A run's summary from what it found. */
export function buildRun(input: RunInput): Run {
  const open = input.findings.filter(counted);
  const widgets: Record<string, RunWidget> = {};
  for (const w of input.widgets) {
    const mine = open.filter((f) => f.widget === w.id);
    const c: RunCounts = {};
    for (const f of mine) c[f.kind] = (c[f.kind] ?? 0) + 1;
    widgets[w.id] = { size: w.size, status: statusOf(c), c, ids: mine.filter((f) => f.kind !== "note").map((f) => f.id) };
  }
  const all = Object.values(widgets);
  const total = (kinds: readonly FindingKind[]) => all.reduce((n, w) => n + sum(w.c, kinds), 0);
  return {
    id: `r${input.at.toString(36)}`,
    at: input.at,
    ...(input.cancelled === undefined ? {} : { cancelled: input.cancelled }),
    config: input.config,
    totals: { widgets: all.length, frames: input.frames, issues: total(ISSUES), withIssues: all.filter((w) => w.status === "issues").length, flags: total(["flag"]), empty: total(["empty"]), unsettled: total(["unsettled"]), looks: total(LOOKS), notes: total(["note"]), durationMs: Math.max(0, input.at - input.startedAt) },
    widgets,
  };
}

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v);
const text = (v: unknown) => (typeof v === "string" ? v : "");
const count = (v: unknown) => (typeof v === "number" && Number.isFinite(v) && v >= 0 ? Math.round(v) : 0);

function readRun(v: unknown): Run | undefined {
  if (!isObject(v) || typeof v.id !== "string" || typeof v.at !== "number" || !isObject(v.config) || !isObject(v.totals) || !isObject(v.widgets)) return undefined;
  const widgets: Record<string, RunWidget> = {};
  for (const [id, w] of Object.entries(v.widgets)) {
    if (!isObject(w) || !isObject(w.c)) continue;
    const c: RunCounts = {};
    for (const k of FINDING_KINDS) if (count(w.c[k])) c[k] = count(w.c[k]);
    widgets[id] = { size: text(w.size), status: statusOf(c), c, ids: Array.isArray(w.ids) ? w.ids.filter((x): x is string => typeof x === "string") : [] };
  }
  const t = v.totals;
  const cfg = v.config;
  return {
    id: v.id,
    at: v.at,
    ...(typeof v.cancelled === "number" ? { cancelled: Math.min(100, Math.max(0, Math.round(v.cancelled))) } : {}),
    config: { panel: text(cfg.panel), spans: text(cfg.spans), look: text(cfg.look), variant: text(cfg.variant), data: text(cfg.data), build: text(cfg.build) },
    totals: { widgets: count(t.widgets), frames: count(t.frames), issues: count(t.issues), withIssues: count(t.withIssues), flags: count(t.flags), empty: count(t.empty), unsettled: count(t.unsettled), looks: count(t.looks), notes: count(t.notes), durationMs: count(t.durationMs) },
    widgets,
  };
}

/** The history a stored text holds; text that is not a v1 history (or not JSON) is none, a run that is malformed is left out. */
export function parseRuns(raw: string | null): RunsState {
  if (!raw) return EMPTY_RUNS;
  try {
    const v: unknown = JSON.parse(raw);
    if (!isObject(v) || !Array.isArray(v.runs)) return EMPTY_RUNS;
    const runs = v.runs.flatMap((r) => readRun(r) ?? []).sort((a, b) => b.at - a.at);
    return { runs, baseline: runs.some((r) => r.id === v.baseline) ? text(v.baseline) : "" };
  } catch {
    return EMPTY_RUNS;
  }
}

export const serializeRuns = (s: RunsState): string => JSON.stringify({ runs: s.runs, baseline: s.baseline });

/**
 * The history kept: runs older than `maxAge` go (the baseline stays), then the oldest until it fits `maxBytes` (the newest run and the
 * baseline are never dropped for size). Newest first.
 */
export function pruneRuns(state: RunsState, now: number, { maxAge = RUNS_MAX_AGE_MS, maxBytes = RUNS_MAX_BYTES }: { maxAge?: number; maxBytes?: number } = {}): RunsState {
  let runs = [...state.runs].sort((a, b) => b.at - a.at).filter((r) => r.id === state.baseline || now - r.at <= maxAge);
  const size = (rs: Run[]) => serializeRuns({ runs: rs, baseline: state.baseline }).length;
  while (runs.length > 1 && size(runs) > maxBytes) {
    const drop = runs.slice(1).reverse().find((r) => r.id !== state.baseline);
    if (!drop) break;
    runs = runs.filter((r) => r !== drop);
  }
  return { runs, baseline: runs.some((r) => r.id === state.baseline) ? state.baseline : "" };
}

/** The history with a run added (a run of the same id is replaced), pruned. */
export const withRun = (state: RunsState, run: Run, now: number): RunsState => pruneRuns({ ...state, runs: [run, ...state.runs.filter((r) => r.id !== run.id)] }, now);

export const withBaseline = (state: RunsState, id: string): RunsState => ({ ...state, baseline: state.runs.some((r) => r.id === id) ? id : "" });

export const withoutRun = (state: RunsState, id: string): RunsState => ({ runs: state.runs.filter((r) => r.id !== id), baseline: state.baseline === id ? "" : state.baseline });

/** What changed between a run and the one it is read against, by finding id, over the widgets both covered. */
export interface RunDiff {
  /** The widgets with findings the other run did not have, and how many. */
  added: Map<string, number>;
  fixed: Map<string, number>;
  addedTotal: number;
  fixedTotal: number;
}

export function diffRuns(run: Run, against: Run): RunDiff {
  const added = new Map<string, number>();
  const fixed = new Map<string, number>();
  for (const [id, w] of Object.entries(run.widgets)) {
    const was = against.widgets[id];
    if (!was) continue;
    const before = new Set(was.ids);
    const now = new Set(w.ids);
    const gained = w.ids.filter((x) => !before.has(x)).length;
    const lost = was.ids.filter((x) => !now.has(x)).length;
    if (gained) added.set(id, gained);
    if (lost) fixed.set(id, lost);
  }
  const total = (m: Map<string, number>) => [...m.values()].reduce((a, b) => a + b, 0);
  return { added, fixed, addedTotal: total(added), fixedTotal: total(fixed) };
}

export type DayGroup = "Today" | "Yesterday" | "Earlier";

const startOfDay = (ms: number) => new Date(new Date(ms).setHours(0, 0, 0, 0)).getTime();

/** Runs grouped by the day they ended (local time), newest first; a group with none is left out. */
export function groupByDay(runs: readonly Run[], now: number): { group: DayGroup; runs: Run[] }[] {
  const today = startOfDay(now);
  const yesterday = startOfDay(today - 12 * 3_600_000);
  const of = (r: Run): DayGroup => (r.at >= today ? "Today" : r.at >= yesterday ? "Yesterday" : "Earlier");
  return (["Today", "Yesterday", "Earlier"] as const).map((group) => ({ group, runs: runs.filter((r) => of(r) === group) })).filter((g) => g.runs.length);
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const two = (n: number) => String(n).padStart(2, "0");

/** `14:32` for a run of today or yesterday, `12 Dec 09:10` for an earlier one. */
export function timeText(at: number, now: number): string {
  const d = new Date(at);
  const hhmm = `${two(d.getHours())}:${two(d.getMinutes())}`;
  return at >= startOfDay(startOfDay(now) - 12 * 3_600_000) ? hhmm : `${d.getDate()} ${MONTHS[d.getMonth()]} ${hhmm}`;
}

/** `12 Dec` for a baseline's chip. */
export const dayText = (at: number): string => `${new Date(at).getDate()} ${MONTHS[new Date(at).getMonth()]}`;

/** `3 min 12 s`. */
export function durationText(ms: number): string {
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`;
}

export type RunChip = "all" | "issues" | "flags" | "looks" | "notes";
export const RUN_CHIPS: readonly RunChip[] = ["all", "issues", "flags", "looks", "notes"];

/** The kinds each of the table's columns counts, in the columns' order. */
export const RUN_COLUMNS: readonly { kind: FindingKind; name: string; tone: "issue" | "flag" | "look" | "note" }[] = [
  { kind: "overflow", name: "Overflow", tone: "issue" },
  { kind: "bleed", name: "Bleed", tone: "issue" },
  { kind: "flag", name: "Theme flag", tone: "flag" },
  { kind: "empty", name: "Empty", tone: "flag" },
  { kind: "truncated", name: "Cut text", tone: "look" },
  { kind: "tiny", name: "Tiny text", tone: "look" },
  { kind: "wasted", name: "Wasted space", tone: "look" },
  { kind: "stacked", name: "Stacked text", tone: "look" },
  { kind: "note", name: "Notes", tone: "note" },
];

const CHIP_KINDS: Readonly<Record<Exclude<RunChip, "all">, readonly FindingKind[]>> = { issues: ISSUES, flags: ["flag", "empty"], looks: LOOKS, notes: ["note"] };

export interface RunRow {
  id: string;
  widget: RunWidget;
  added: number;
  fixed: number;
}

export interface RunFilter {
  chip: RunChip;
  /** One column's kind; unset: any. */
  kind?: FindingKind;
  /** Only the rows that changed against the run read against. */
  changed: boolean;
}

const WORST: Readonly<Record<RunStatus, number>> = { issues: 0, flags: 1, unsettled: 2, clean: 3 };

/** The table's rows: the run's widgets, worst first (then most findings, then by id), as the filters leave them. */
export function runRows(run: Run, diff: RunDiff | undefined, f: RunFilter, titleOf: (id: string) => string = (id) => id): RunRow[] {
  const has = (w: RunWidget, kinds: readonly FindingKind[]) => sum(w.c, kinds) > 0;
  const weight = (w: RunWidget) => Object.values(w.c).reduce((a, b) => a + b, 0);
  return Object.entries(run.widgets)
    .map(([id, widget]): RunRow => ({ id, widget, added: diff?.added.get(id) ?? 0, fixed: diff?.fixed.get(id) ?? 0 }))
    .filter((r) => (f.chip === "all" || has(r.widget, CHIP_KINDS[f.chip])) && (!f.kind || has(r.widget, [f.kind])) && (!f.changed || r.added + r.fixed > 0))
    .sort((a, b) => WORST[a.widget.status] - WORST[b.widget.status] || weight(b.widget) - weight(a.widget) || titleOf(a.id).localeCompare(titleOf(b.id)));
}

/** How many widgets each chip lists. */
export const chipTotals = (run: Run): Record<RunChip, number> =>
  Object.fromEntries(RUN_CHIPS.map((c) => [c, Object.values(run.widgets).filter((w) => c === "all" || sum(w.c, CHIP_KINDS[c]) > 0).length])) as Record<RunChip, number>;

/** A run as a download: its summary and what it was read against. */
export const exportRun = (run: Run, baseline: string): string => JSON.stringify({ format: "sidegrid-qa-run", version: 1, baseline: baseline === run.id, run }, null, 2);

/** The storage a history lives in: the part of `Storage` it uses. */
export type RunsStorage = Pick<Storage, "getItem" | "setItem">;

export interface RunsStore {
  get(): RunsState;
  subscribe(fn: () => void): () => void;
  add(run: Run): void;
  setBaseline(id: string): void;
}

/** The history in `storage` (none: the page's own `localStorage`, if it has one), read once and written on each change; a write refused (storage full) drops the oldest run and tries again. */
export function createRunsStore(storage: RunsStorage | undefined, now: () => number = Date.now): RunsStore {
  let state = pruneRuns(parseRuns(storage?.getItem(RUNS_KEY) ?? null), now());
  const listeners = new Set<() => void>();
  const write = () => {
    for (let tries = 0; tries < 20; tries++) {
      try {
        storage?.setItem(RUNS_KEY, serializeRuns(state));
        return;
      } catch {
        const oldest = [...state.runs].reverse().find((r) => r.id !== state.baseline && r.id !== state.runs[0]?.id);
        if (!oldest) return;
        state = withoutRun(state, oldest.id);
      }
    }
  };
  const set = (next: RunsState) => {
    state = next;
    write();
    for (const fn of listeners) fn();
  };
  return {
    get: () => state,
    subscribe: (fn) => (listeners.add(fn), () => void listeners.delete(fn)),
    add: (run) => set(withRun(state, run, now())),
    setBaseline: (id) => set(withBaseline(state, id)),
  };
}

const localStore = (): Storage | undefined => {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
};

/** The page's history. */
export const runsStore = createRunsStore(localStore());
