// What a screen names and can't have, in a sentence for whoever stands in front of the display.
import type { WireOwnScreen } from "../formats/types";
import { own as has } from "./own";

/** Why a widget, a theme or a screen isn't there, by its name. Undefined when it is. */
export function whyGone(
  name: string,
  { gone, lacks }: Pick<WireOwnScreen, "gone" | "lacks">,
  kind: "widget" | "theme" | "screen" = "widget",
): string | undefined {
  if (!gone.includes(name)) return undefined;
  const [from = "", own = ""] = name.split("/");
  // Its own name is one of a file: nobody in front of a display has ever read it.
  if (from === "mine") return `Custom ${kind} missing. Check Studio.`;
  if (!from.includes(".")) return `${name} is gone.`;
  switch (has(lacks, from)) {
    case "missing":
      return `This needs the package ${from}. Install it in Sidegrid.`;
    case "changed":
      return `Package ${from} disabled because files changed. Check Marketplace.`;
    case "unfit":
      return `Incompatible version of ${from}. Check Marketplace for updates.`;
    case "pulled":
      return `Themely withdrew this version of ${from}. Check Marketplace for a replacement.`;
    case "unvouched":
      return `Package ${from} disabled. Themely no longer verifies it. Check Marketplace.`;
    case "busy":
      return `Close the app using the files for ${from} and retry.`;
    default:
      return `${from} no longer includes ${own}. Check Marketplace.`;
  }
}

/** Why the script of a widget isn't there. */
export const whyNoScript = (scripts: WireOwnScreen["scripts"]) =>
  scripts
    ? "Missing widget script. Restore view.js in the widget folder."
    : "Scripts disabled. Check Settings › Safety.";
