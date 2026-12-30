import { useSyncExternalStore } from "react";
import { onAgain, theLive } from "../live.ts";
import { beforeMoving } from "../moved.ts";
import * as server from "../server.ts";
import type { Doc, State } from "./document.ts";
import { Files, type Kinds } from "./files.ts";
import { Unsaved } from "./unsaved.ts";

/** The documents of this window. */
const others = navigator.locks ? undefined : new BroadcastChannel("sidegrid-unsaved");
const unsaved = new Unsaved(localStorage, navigator.locks, others);
export const files = new Files(server, unsaved);

theLive().on("files", ({ files: changed }) => {
  for (const { kind, id, file, version } of changed) {
    if (file === undefined) files.told(kind, id, version);
    else if (kind === "widgets" && file === "view.js") files.told("scripts", id, version);
  }
});
theLive().on("restored", () => files.restored());
onAgain(() => files.again());

beforeMoving({ save: () => files.flush(), isOwn: unsaved.isOwn });
window.addEventListener("pagehide", () => void files.flush());

/** A document and how it stands, drawn again when that changes. `file` has `change`, `undo` and `redo`. */
export function useFile<K extends keyof Kinds>(
  kind: K,
  id?: string,
  without?: Kinds[K],
  clashesOf?: (doc: Kinds[K], among?: Kinds[K]) => string[],
): State<Kinds[K]> & { file: Doc<Kinds[K]> } {
  const file = files.open(kind, id, without, clashesOf);
  return { ...useSyncExternalStore(file.listen, file.state), file };
}
