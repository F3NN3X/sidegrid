// Which article is about where the user is. An address in Help is an article, or a heading in one: `edit/several-at-once`. Of a widget it
// is `widget:sidegrid/cpu`, and "" is the list of all.
import { address } from "../frame/address.ts";

/** By the section, or by a part of it that has its own. A test holds that every section is here, and that each of these is there. */
export const OF_SECTION: Readonly<Record<string, string>> = {
  screens: "displays",
  "screens/new": "first-screen",
  "first-run": "first-screen",
  edit: "edit",
  "edit/pinned": "pinned",
  theme: "themes",
  widgets: "widgets",
  builder: "own-widgets",
  library: "library",
  marketplace: "packages",
  "marketplace/installed": "packages/what-is-installed",
  "marketplace/yours": "own-packages/publish-on-themely",
  "marketplace/try": "packages/try-one-first",
  rules: "sidegrid/rules",
  "rules/alerts": "alerts",
  "rules/scenes": "scenes",
  "rules/island": "island",
  "rules/history": "alerts/what-there-was",
  sources: "connections",
  "sources/decks": "connections/stream-deck",
  "sources/agents": "coding-agents",
  "sources/values": "values/look-at-a-value",
};

/** By the group in Settings. */
export const OF_SETTINGS: Readonly<Record<string, string>> = {
  start: "settings/start",
  look: "settings/appearance",
  units: "settings/units-and-time",
  network: "settings/network",
  touch: "settings/touch",
  updates: "settings/updates",
  backups: "files-and-backups/make-a-backup",
  safety: "settings/safety",
  trouble: "troubleshooting/the-log-and-the-report",
  about: "coming-from-infopanel-studio",
};

/** Which of the app's windows this is. The studio has none of these names. */
export const windowIs = new URLSearchParams(location.search).get("window");

/**
 * What a part of the page says of itself with `data-help` wins: the dialog that is open, what has the focus, and then what the details
 * are about, such as the widget that is chosen.
 */
export function whereNow(): string {
  const dialog = [...document.querySelectorAll("dialog[open]:not([data-help-panel])")].at(-1);
  const said =
    dialog?.closest<HTMLElement>("[data-help]") ??
    document.activeElement?.closest<HTMLElement>("[data-help]") ??
    document.querySelector<HTMLElement>("aside > header[data-help]");
  if (said?.dataset.help) return said.dataset.help;
  const { section, rest } = address();
  if (windowIs === "settings") return OF_SETTINGS[section] ?? "settings";
  // The screen and the page come first there.
  const [first, , part] = rest;
  if (section === "edit") return OF_SECTION[`edit/${part}`] ?? OF_SECTION.edit ?? "";
  return OF_SECTION[`${section}/${first}`] ?? OF_SECTION[section] ?? "";
}
