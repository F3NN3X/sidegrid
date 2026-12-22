import type { ComponentType } from "react";
import type { IconName } from "../../ui/icon.tsx";

export interface SectionProps {
  /** What the address says after the section. */
  rest: string[];
}

export interface Section {
  /** Its folder, and its name in the address. */
  id: string;
  title: string;
  icon: IconName;
  /** Its page, which is fetched when it is opened for the first time. */
  load: () => Promise<{ default: ComponentType<SectionProps> }>;
}

/** The sections, as the dock has them from the top. Only what does something is here. The first one is open at the start. */
export const SECTIONS: readonly [Section, ...Section[]] = [
  { id: "screens", title: "Screens", icon: "screens", load: () => import("../screens/section.tsx") },
  { id: "edit", title: "Edit", icon: "edit", load: () => import("../edit/section.tsx") },
  { id: "theme", title: "Theme", icon: "palette", load: () => import("../theme/section.tsx") },
  { id: "widgets", title: "Widgets", icon: "widgets", load: () => import("../widgets/section.tsx") },
  { id: "library", title: "Library", icon: "library", load: () => import("../library/section.tsx") },
  { id: "marketplace", title: "Marketplace", icon: "marketplace", load: () => import("../marketplace/section.tsx") },
  { id: "rules", title: "Rules", icon: "rules", load: () => import("../rules/section.tsx") },
  { id: "sources", title: "Data sources", icon: "sources", load: () => import("../sources/section.tsx") },
];
