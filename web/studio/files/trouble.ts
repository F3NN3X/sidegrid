import type { State } from "./document.ts";

/** Why something isn't saved. Undefined: it is, or it is on its way. */
export function troubleOf({ is, why, findings }: Omit<State<object>, "doc">): string | undefined {
  if (is === "gone") return "Server not responding. Changes will save when it reconnects.";
  if (is === "waiting" || is === "broken") return why ?? "Can't save right now. Try again.";
  if (is !== "refused") return undefined;
  const wrong = findings.find(({ level }) => level === "error");
  return `Not saved yet: ${wrong ? `${wrong.problem} (${wrong.at}).` : why}`;
}
