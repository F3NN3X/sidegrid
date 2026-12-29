import type { WireBackupCounts, WireBackupFile } from "../../../formats/types.ts";

export const WHY: Record<WireBackupFile["why"], string> = {
  you: "Manual backup",
  update: "Before an update",
  restore: "Before restore",
  reset: "Before reset",
  schedule: "Scheduled",
  file: "Imported",
  unknown: "Unknown backup type",
};

/** What is counted, in the order it is shown. */
export const PARTS: { key: Exclude<keyof WireBackupCounts, "settings" | "others">; one: string; title: string }[] = [
  { key: "screens", one: "screen", title: "Screens" },
  { key: "widgets", one: "widget", title: "Custom widgets" },
  { key: "pieces", one: "shared part", title: "Shared parts" },
  { key: "themes", one: "theme", title: "Custom themes" },
  { key: "changes", one: "changed theme", title: "Changes to themes" },
  { key: "files", one: "library file", title: "Library files" },
  { key: "displays", one: "display", title: "Displays" },
  { key: "connections", one: "connection", title: "Connections" },
  { key: "scenes", one: "scene", title: "Scenes" },
  { key: "alerts", one: "alert", title: "Alerts" },
];

/** Such as "3 screens, 1 display and settings". */
export function insideOf(counts: WireBackupCounts): string {
  const parts = PARTS.flatMap(({ key, one }) => {
    const count = counts[key] ?? 0;
    return count > 0 ? [`${count} ${one}${count === 1 ? "" : "s"}`] : [];
  });
  if (counts.settings) parts.push("settings");
  const last = parts.pop();
  if (!last) return "nothing of your own";
  return parts.length > 0 ? `${parts.join(", ")} and ${last}` : last;
}
