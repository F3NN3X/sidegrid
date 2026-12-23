// The pictures beside a screen that something pinned names, for when it is pinned on another screen too: those are beside that one then.
import type { WirePicture } from "../../../formats/types.ts";
import { pathOf } from "../../files/whole.ts";
import { ask } from "../../server.ts";

const BESIDE = "files/";

/** What it names of the files beside its screen, wherever in it. */
export function besideIn(node: unknown): string[] {
  if (typeof node === "string") return node.startsWith(BESIDE) ? [node] : [];
  return typeof node === "object" && node !== null ? Object.values(node).flatMap(besideIn) : [];
}

/** The same with other names for them. */
export function renamed<T>(node: T, names: ReadonlyMap<string, string>): T {
  if (typeof node === "string") return (names.get(node) ?? node) as T;
  if (Array.isArray(node)) return node.map((one) => renamed(one, names)) as T;
  if (typeof node !== "object" || node === null) return node;
  return Object.fromEntries(Object.entries(node).map(([key, one]) => [key, renamed(one, names)])) as T;
}

/** Puts these beside another screen. What each is called there: one that can't be put there is not among them. */
export async function bring(from: string, to: string, all: Iterable<string>): Promise<Map<string, string>> {
  const names = new Map<string, string>();
  for (const name of new Set(all)) {
    const path = name.split("/").map(encodeURIComponent).join("/");
    try {
      const file = await ask(`/api/screens/mine/${encodeURIComponent(from)}/${path}`);
      if (!file.ok) continue;
      const kept = await ask(`${pathOf("screens", to)}/files`, { method: "POST", body: await file.blob() });
      if (kept.ok) names.set(name, ((await kept.json()) as WirePicture).picture);
    } catch {
      // The server is gone.
    }
  }
  return names;
}
