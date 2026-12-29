import type { ComponentType } from "react";
import type { IconName } from "../../ui/icon.tsx";
import { isEditor } from "../editor.ts";

export interface SectionProps {
  /** What the address says after the section. */
  rest: string[];
}

export interface Section {
  /** Its folder, and its name in the address. */
  id: string;
  title: string;
  /** What search finds it by too. */
  also?: string;
  icon: IconName;
  /** It opens from this section, and has no place of its own in the dock. */
  of?: string;
  /** What its address can have after its name, wherever the user is: what Help leads to. */
  parts?: readonly string[];
  /** It has the window for itself: the dock would lead away from it. */
  isAlone?: boolean;
  /** Its page, which is fetched when it is opened for the first time. */
  load: () => Promise<{ default: ComponentType<SectionProps> }>;
}

/** What is done on the PC that runs Sidegrid alone. */
const HERE = ["first-run", "marketplace", "rules", "sources"];
/** Whether another PC can't use this one. Where something leads there, it says so. */
export const isShut = (id: string) => isEditor && HERE.includes(id);

/** The sections, as the dock has them from the top. Only what does something is here. The first one is open at the start. */
export const SECTIONS: readonly [Section, ...Section[]] = [
  {
    id: "screens",
    title: "Screens",
    also: "displays monitors pair devices touch touchscreen",
    icon: "screens",
    parts: ["new"],
    load: () => import("../screens/section.tsx"),
  },
  {
    id: "first-run",
    title: "Initial setup",
    icon: "screens",
    of: "screens",
    isAlone: true,
    load: () => import("../first-run/section.tsx"),
  },
  { id: "edit", title: "Edit", icon: "edit", load: () => import("../edit/section.tsx") },
  { id: "theme", title: "Theme", icon: "palette", load: () => import("../theme/section.tsx") },
  {
    id: "widgets",
    title: "Widgets",
    icon: "widgets",
    parts: ["shared-parts"],
    load: () => import("../widgets/section.tsx"),
  },
  {
    id: "builder",
    title: "Edit widget",
    icon: "widgets",
    of: "widgets",
    parts: ["new"],
    load: () => import("../builder/section.tsx"),
  },
  { id: "library", title: "Library", icon: "library", load: () => import("../library/section.tsx") },
  {
    id: "marketplace",
    title: "Marketplace",
    icon: "marketplace",
    parts: ["installed", "yours"],
    load: () => import("../marketplace/section.tsx"),
  },
  {
    id: "rules",
    title: "Rules",
    icon: "rules",
    parts: ["pages", "alerts", "scenes", "island", "history"],
    load: () => import("../rules/section.tsx"),
  },
  {
    id: "sources",
    title: "Data sources",
    also: "connections",
    icon: "sources",
    parts: ["connections", "decks", "agents", "values"],
    load: () => import("../sources/section.tsx"),
  },
];
