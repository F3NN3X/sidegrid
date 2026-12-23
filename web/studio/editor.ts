// The studio on another PC. That one may change screens, widgets, themes and the library, and nothing that belongs to the PC that runs
// Sidegrid. The server says no to the rest whatever is shown here: this only keeps what can't be done out of the way.

/** Whether this is it: its page says so (web/editor/index.html). */
export const isEditor = globalThis.document?.documentElement.dataset.for === "editor";

/** What is said wherever something leads to what it may not do. */
export const ONLY_HERE = "This can only be done on the PC that runs Sidegrid.";

/** Its key isn't good now. `away`: it was sent away. `off`: other PCs may not edit at the moment. */
export type Shut = "away" | "off";
export const SHUT = "sidegrid-shut";
