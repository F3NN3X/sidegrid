import { moveOldKeys } from "@/lib/stored-names";
import { CANVASES, parsePanel, parseSpans, type Canvas, type LookKind, type QaUrl } from "@/qa/engine";

/**
 * Widget QA's Settings, kept in the browser (`localStorage`): the defaults the page starts with when its address does not say, which
 * looks reads the Looks chip shows, and the live strip. There is no Data default: the page always starts on Fixtures.
 */

export const SETTINGS_KEY = "sidegrid.qa.settings.v1";

moveOldKeys(); // what an older version stored under its old name

export const LOOK_READS: readonly LookKind[] = ["truncated", "tiny", "wasted", "stacked"];

export interface QaSettings {
  /** A Panel as the URL writes it; "": the user's active screen. */
  panel: string;
  /** "": the sizes that suit the panel; `classic`; or spans asked for, `2x1,3x1`. */
  spans: string;
  look: string;
  variant: string;
  /** What the page opens on, unless its address names a widget or a canvas. */
  canvas: Canvas;
  /** The looks reads the Looks chip lists. */
  reads: Record<LookKind, boolean>;
  /** The agent live strip under the top bar. */
  strip: boolean;
}

export const DEFAULT_SETTINGS: QaSettings = { panel: "", spans: "", look: "", variant: "", canvas: "sizes", reads: { truncated: true, tiny: true, wasted: true, stacked: true }, strip: true };

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v);
const text = (v: unknown) => (typeof v === "string" ? v : "");

/** The settings a stored text holds; anything it cannot read is the default. */
export function parseSettings(raw: string | null): QaSettings {
  if (!raw) return DEFAULT_SETTINGS;
  try {
    const v: unknown = JSON.parse(raw);
    if (!isObject(v)) return DEFAULT_SETTINGS;
    const reads = isObject(v.reads) ? v.reads : {};
    const panel = text(v.panel);
    const spans = text(v.spans);
    return {
      panel: parsePanel(panel) ? panel : "",
      spans: spans === "classic" || parseSpans(spans).length ? spans : "",
      look: text(v.look),
      variant: text(v.look) ? text(v.variant) : "",
      canvas: CANVASES.find((c) => c === v.canvas) ?? DEFAULT_SETTINGS.canvas,
      reads: Object.fromEntries(LOOK_READS.map((k) => [k, reads[k] !== false])) as Record<LookKind, boolean>,
      strip: v.strip !== false,
    };
  } catch {
    return DEFAULT_SETTINGS;
  }
}

export const serializeSettings = (s: QaSettings): string => JSON.stringify(s);

/** How many fields differ: what the footer counts as unsaved changes. */
export function changesIn(a: QaSettings, b: QaSettings): number {
  const flat = (s: QaSettings) => [s.panel, s.spans, s.look, s.variant, s.canvas, s.strip, ...LOOK_READS.map((k) => s.reads[k])];
  const [x, y] = [flat(a), flat(b)];
  return x.filter((v, i) => v !== y[i]).length;
}

/**
 * The page's starting state with the defaults laid in where the address does not set them: a Panel, the spans (or Classic sizes), a
 * Look, and the canvas (unless a widget is named). What the address sets wins; Data is never defaulted.
 */
export function applyDefaults(url: QaUrl, search: string, s: QaSettings): QaUrl {
  const q = new URLSearchParams(search);
  const panel = !q.has("panel") && s.panel ? parsePanel(s.panel) : undefined;
  const classic = !q.has("spans") && !q.has("sizes") && s.spans === "classic";
  const spans = !q.has("spans") && !q.has("sizes") && s.spans && !classic ? parseSpans(s.spans) : [];
  const look = !q.has("look") && s.look;
  return {
    ...url,
    ...(panel ? { panel } : {}),
    ...(classic ? { classic } : {}),
    ...(spans.length ? { spans } : {}),
    ...(look ? { look: s.look, variant: q.has("variant") ? url.variant : s.variant } : {}),
    ...(!q.has("canvas") && !q.has("w") && s.canvas !== url.canvas ? { canvas: s.canvas } : {}),
  };
}

export interface SettingsStore {
  get(): QaSettings;
  subscribe(fn: () => void): () => void;
  save(s: QaSettings): void;
}

export function createSettingsStore(storage: Pick<Storage, "getItem" | "setItem"> | undefined): SettingsStore {
  let state = parseSettings(storage?.getItem(SETTINGS_KEY) ?? null);
  const listeners = new Set<() => void>();
  return {
    get: () => state,
    subscribe: (fn) => (listeners.add(fn), () => void listeners.delete(fn)),
    save: (s) => {
      state = s;
      try {
        storage?.setItem(SETTINGS_KEY, serializeSettings(s));
      } catch {
        // a full or refused storage keeps the settings for this visit
      }
      for (const fn of listeners) fn();
    },
  };
}

const localStore = (): Storage | undefined => {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
};

/** The page's settings. */
export const settingsStore = createSettingsStore(localStore());
