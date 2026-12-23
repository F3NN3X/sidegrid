import type { SectionProps } from "../frame/sections.ts";
import { AlertsTab } from "./alerts/alerts.tsx";
import { IslandTab } from "./island/island.tsx";
import { PagesTab } from "./pages/pages.tsx";
import { partOf } from "./part.ts";

/** What happens by itself: `#rules/pages/desk/main`, `#rules/alerts/hot` and `#rules/island/desk`. */
export default function RulesSection({ rest: all }: SectionProps) {
  const { part, rest } = partOf(all);
  if (part === "island") return <IslandTab rest={rest} />;
  return part === "alerts" ? <AlertsTab rest={rest} /> : <PagesTab rest={rest} />;
}
