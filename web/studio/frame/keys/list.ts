// Every shortcut of the studio, said once: its keys, its words and where it holds. What hears a key asks `is`, and `?` shows this list.
// tests of this folder hold that no other file of the studio reads a shortcut's keys by itself.

export type Where = "all" | "edit" | "builder" | "theme" | "marketplace" | "rules" | "library";

export interface Shortcut {
  /** Any one of them does it, such as `Ctrl+Shift+Z`. */
  keys: readonly string[];
  does: string;
  in: readonly Where[];
  /** How the keys are written, where that isn't the list of them. */
  as?: string;
  /** It does it whatever else is held down. */
  any?: boolean;
}

const UNDOES: readonly Where[] = ["edit", "builder", "theme", "rules"];
const ARROWS = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"];

export const SHORTCUTS = {
  close: { keys: ["Escape"], does: "Close what is on top", in: ["all"], any: true },
  search: { keys: ["Ctrl+K"], does: "Search", in: ["all"] },
  shortcuts: { keys: ["?"], does: "Show the shortcuts", in: ["all"] },
  help: { keys: ["F1"], does: "Open Help for where you are", in: ["all"] },
  settings: { keys: ["Ctrl+,"], does: "Open Settings", in: ["all"] },
  part: {
    keys: ["F6", "Shift+F6"],
    does: "Go to the next part of the window, or back",
    in: ["all"],
    as: "F6 or Shift+F6",
  },
  undo: { keys: ["Ctrl+Z"], does: "Undo", in: UNDOES },
  redo: { keys: ["Ctrl+Y", "Ctrl+Shift+Z"], does: "Redo", in: UNDOES },

  add: { keys: ["/"], does: "Add widgets and values", in: ["edit"] },
  unchoose: { keys: ["Escape"], does: "Choose nothing", in: ["edit"], any: true },
  round: { keys: ["Tab"], does: "Go from widget to widget", in: ["edit"], any: true },
  more: {
    keys: ["Ctrl+Enter", "Shift+Enter", "Ctrl+Space", "Shift+Space"],
    does: "Choose one more, or one less",
    in: ["edit"],
    as: "Ctrl or Shift with Enter",
  },
  selectAll: { keys: ["Ctrl+A"], does: "Choose all on the page", in: ["edit"] },
  copy: { keys: ["Ctrl+C"], does: "Copy", in: ["edit"] },
  paste: { keys: ["Ctrl+V"], does: "Paste", in: ["edit"] },
  duplicate: { keys: ["Ctrl+D"], does: "Duplicate", in: ["edit"] },
  hide: { keys: ["Ctrl+H"], does: "Hide, or show again", in: ["edit"] },
  lock: { keys: ["Ctrl+L"], does: "Lock, or unlock", in: ["edit"] },
  remove: { keys: ["Delete", "Backspace"], does: "Remove", in: ["edit"], any: true },
  move: { keys: ARROWS, does: "Move the chosen widget", in: ["edit"], as: "Arrows" },
  resize: {
    keys: ARROWS.map((arrow) => `Shift+${arrow}`),
    does: "Make it larger or smaller",
    in: ["edit"],
    as: "Shift+Arrows",
  },
  drop: { keys: ["Enter"], does: "Let go of a widget where the arrows hold it", in: ["edit"], any: true },
  keep: { keys: ["Escape"], does: "Leave it where it was", in: ["edit"], any: true },
  renamePage: { keys: ["F2"], does: "Rename the page", in: ["edit"], any: true },
  pageLeft: { keys: ["Ctrl+ArrowLeft"], does: "Move the page left", in: ["edit"] },
  pageRight: { keys: ["Ctrl+ArrowRight"], does: "Move the page right", in: ["edit"] },
  pan: { keys: ["Space"], does: "Move the view while it is down", in: ["edit"], any: true },
  fit: { keys: ["Ctrl+0"], does: "As large as there is room for", in: ["edit"] },
  zoomIn: { keys: ["+", "Ctrl++"], does: "Zoom in", in: ["edit"], as: "+" },
  zoomOut: { keys: ["-", "Ctrl+-"], does: "Zoom out", in: ["edit"], as: "-" },

  save: { keys: ["Ctrl+S"], does: "Save as yours", in: ["builder"] },
  file: { keys: ["Ctrl+E"], does: "Its file as text, or its parts again", in: ["builder"] },
  findValue: { keys: ["/"], does: "Find a value", in: ["builder"] },
  addPart: { keys: ["Insert"], does: "Add a part", in: ["builder"] },
  copyPart: { keys: ["Ctrl+D"], does: "A copy of the part beside it", in: ["builder"] },
  deletePart: { keys: ["Delete"], does: "Delete the part", in: ["builder"] },
  earlier: { keys: ["Alt+ArrowUp"], does: "Move the part up in the list", in: ["builder"] },
  later: { keys: ["Alt+ArrowDown"], does: "Move the part down in the list", in: ["builder"] },
  out: { keys: ["Alt+ArrowLeft"], does: "Move the part out of what it lies in", in: ["builder"] },
  into: { keys: ["Alt+ArrowRight"], does: "Put the part together with the one beside it", in: ["builder"] },
  back: { keys: ["Escape"], does: "Go back a step", in: ["builder", "marketplace", "theme"] },

  allFiles: { keys: ["Ctrl+A"], does: "Choose all", in: ["library"] },
  deleteFiles: { keys: ["Delete"], does: "Delete what is chosen", in: ["library"], any: true },
  noFiles: { keys: ["Escape"], does: "Choose nothing", in: ["library"], any: true },
} as const satisfies Record<string, Shortcut>;

export type ShortcutId = keyof typeof SHORTCUTS;

interface Held {
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}

/** Whether a key that was typed is this shortcut. */
export function isKey(event: Held & { key: string }, id: ShortcutId): boolean {
  const { keys, any }: Shortcut = SHORTCUTS[id];
  return keys.some((written) => {
    const [, held = "", name = ""] = /^((?:(?:Ctrl|Shift|Alt)\+)*)(.+)$/.exec(written) ?? [];
    if (event.key.toLowerCase() !== (name === "Space" ? " " : name.toLowerCase())) return false;
    if (any) return true;
    if (event.ctrlKey !== held.includes("Ctrl") || event.altKey !== held.includes("Alt") || event.metaKey) return false;
    // A sign such as ? or / needs Shift on some keyboards and not on others.
    const isShiftSaid = /^([a-z]|Arrow\w+)$/i.test(name);
    return isShiftSaid ? event.shiftKey === held.includes("Shift") : event.shiftKey || !held.includes("Shift");
  });
}

const SHORT: Record<string, string> = {
  Delete: "Del",
  Escape: "Esc",
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
};

/** The keys of a shortcut as they are written for who reads. */
export function keysOf(id: ShortcutId): string {
  const { keys, as }: Shortcut = SHORTCUTS[id];
  return as ?? (keys[0] ?? "").replace(/Delete|Escape|Arrow(Left|Right|Up|Down)/, (name) => SHORT[name] ?? name);
}

// What is held down with a press of the pointer, or with a key that only goes through a list.
export const isCtrl = ({ ctrlKey }: { ctrlKey: boolean }) => ctrlKey;
export const isMore = ({ ctrlKey, shiftKey }: { ctrlKey: boolean; shiftKey: boolean }) => ctrlKey || shiftKey;
export const isAlt = ({ altKey }: { altKey: boolean }) => altKey;
export const isPlain = ({ ctrlKey, altKey, metaKey }: Omit<Held, "shiftKey">) => !ctrlKey && !altKey && !metaKey;

/** What is done with the pointer, shown with the rest. */
export const PRESSES: readonly { keys: string; does: string; in: readonly Where[] }[] = [
  { keys: "Ctrl or Shift with a press", does: "Choose several", in: ["edit"] },
  { keys: "Ctrl with the wheel", does: "Zoom", in: ["edit"] },
];
