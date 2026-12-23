import type { SectionProps } from "../frame/sections.ts";
import { AlertsTab } from "./alerts/alerts.tsx";
import { PagesTab } from "./pages/pages.tsx";
import { partOf } from "./part.ts";

/** What happens by itself: `#rules/pages/desk/main` and `#rules/alerts/hot`. */
export default function RulesSection({ rest: all }: SectionProps) {
  const { part, rest } = partOf(all);
  return part === "alerts" ? <AlertsTab rest={rest} /> : <PagesTab rest={rest} />;
}
