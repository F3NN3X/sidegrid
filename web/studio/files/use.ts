import { useSyncExternalStore } from "react";
import * as server from "../server.ts";
import type { Doc, State } from "./document.ts";
import { Files, type Kinds } from "./files.ts";
import { Unsaved } from "./unsaved.ts";

/** The documents of this window. */
export const files = new Files(server, new Unsaved(localStorage, navigator.locks));

window.addEventListener("pagehide", () => void files.flush());

/** A document and how it stands, drawn again when that changes. `file` has `change`, `undo` and `redo`. */
export function useFile<K extends keyof Kinds>(
  kind: K,
  id?: string,
  without?: Kinds[K],
): State<Kinds[K]> & { file: Doc<Kinds[K]> } {
  const file = files.open(kind, id, without);
  return { ...useSyncExternalStore(file.listen, file.state), file };
}
