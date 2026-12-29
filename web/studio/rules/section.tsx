import type { SectionProps } from "../frame/sections.ts";
import { AlertsTab } from "./alerts/alerts.tsx";
import { HistoryTab } from "./history/history.tsx";
import { IslandTab } from "./island/island.tsx";
import { PagesTab } from "./pages/pages.tsx";
import { partOf } from "./part.ts";
import { ScenesTab } from "./scenes/scenes.tsx";

/** What happens by itself: `#rules/pages/desk/main`, `#rules/alerts/hot`, `#rules/scenes/night`, `#rules/island/desk` and `#rules/history`. */
export default function RulesSection({ rest: all }: SectionProps) {
  const { part, rest } = partOf(all);
  if (part === "island") return <IslandTab rest={rest} />;
  if (part === "scenes") return <ScenesTab rest={rest} />;
  if (part === "history") return <HistoryTab />;
  return part === "alerts" ? <AlertsTab rest={rest} /> : <PagesTab rest={rest} />;
}
