import type { WireBackupCounts, WireBackupFile } from "../../../formats/types.ts";

const when = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

export const madeAt = ({ made }: WireBackupFile) => {
  const at = new Date(made);
  return Number.isNaN(at.getTime()) ? made : when.format(at);
};

export const WHY: Record<WireBackupFile["why"], string> = {
  you: "You made it",
  update: "Before an update",
  restore: "Before another one was put back",
  reset: "Before everything was reset",
  file: "From a file",
  unknown: "It doesn't say why it was made",
};

/** What is counted, in the order it is shown. */
export const PARTS: { key: Exclude<keyof WireBackupCounts, "settings">; one: string; title: string }[] = [
  { key: "screens", one: "screen", title: "Screens" },
  { key: "widgets", one: "widget", title: "Widgets of your own" },
  { key: "themes", one: "theme", title: "Themes of your own" },
  { key: "changes", one: "changed theme", title: "Changes to themes" },
  { key: "files", one: "library file", title: "Files in the library" },
  { key: "displays", one: "display", title: "Displays" },
  { key: "connections", one: "connection", title: "Connections" },
  { key: "alerts", one: "alert", title: "Alerts" },
];

/** Such as "3 screens, 1 display and settings". */
export function insideOf(counts: WireBackupCounts): string {
  const parts = PARTS.flatMap(({ key, one }) => {
    const count = counts[key];
    return count > 0 ? [`${count} ${one}${count === 1 ? "" : "s"}`] : [];
  });
  if (counts.settings) parts.push("settings");
  const last = parts.pop();
  if (!last) return "nothing of your own";
  return parts.length > 0 ? `${parts.join(", ")} and ${last}` : last;
}
