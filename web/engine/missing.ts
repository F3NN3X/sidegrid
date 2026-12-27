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
  if (from === "mine") return `This ${kind} of yours isn't there any more.`;
  if (!from.includes(".")) return `${name} is gone.`;
  switch (has(lacks, from)) {
    case "missing":
      return `This needs the package ${from}. Install it in Sidegrid.`;
    case "changed":
      return `The files of the package ${from} were changed, so it isn't used. Look at it in Sidegrid.`;
    case "unfit":
      return `This isn't used with the version of ${from} that is installed. Sidegrid says what helps.`;
    case "pulled":
      return `Themely took this version of the package ${from} back, so it isn't used. Look at it in Sidegrid.`;
    case "unvouched":
      return `Themely doesn't vouch for the package ${from} any more, so it isn't used. Look at it in Sidegrid.`;
    case "busy":
      return `The package ${from} can't be read now: another program holds its files.`;
    default:
      return `${own} is not in ${from} any more.`;
  }
}

/** Why the script of a widget isn't there. */
export const whyNoScript = (scripts: WireOwnScreen["scripts"]) =>
  scripts ? "This widget's script isn't there: its folder has no view.js." : "Scripts are switched off in Sidegrid.";
