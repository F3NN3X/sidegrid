import type { Widget } from "../formats/types.ts";

// The studio on another PC. That one may change screens, widgets, themes and the library, and nothing that belongs to the PC that runs
// Sidegrid. The server says no to the rest whatever is shown here: this only keeps what can't be done out of the way.

/** Whether this is it: its page says so (web/editor/index.html). */
export const isEditor = globalThis.document?.documentElement.dataset.for === "editor";

/** What is said wherever something leads to what it may not do. */
export const ONLY_HERE = "This can only be done on the PC that runs Sidegrid.";

/** What it brings in from nowhere, and what it can take instead. */
export const NO_ADDRESS =
  "A new web page or a picture from the internet can only be added on the PC that runs Sidegrid. Pictures of the library work here.";
export const NO_CHANGE =
  "This widget has a web page or a script in it, so it can only be used, changed and copied on the PC that runs Sidegrid.";
/** The widget whose address is all that can't be changed here. */
export const WEB_PAGE = "sidegrid/web-page";

/** Whether there is a web page or a script in it, as the server sees it (crates/sidegrid-server/src/http/editors.rs). */
const carries = (part: unknown): boolean =>
  typeof part === "object" &&
  part !== null &&
  (["web", "script"].some((key) => {
    const own = (part as Record<string, unknown>)[key];
    return own !== undefined && (typeof own !== "object" || own === null || Array.isArray(own));
  }) ||
    Object.values(part).some(carries));

/** Whether this widget is none to use or change here. */
export const isHeld = (widget: Widget | undefined): boolean => isEditor && carries(widget);

/** Its key isn't good now. `away`: it was sent away. `off`: other PCs may not edit at the moment. */
export type Shut = "away" | "off";
export const SHUT = "sidegrid-shut";
