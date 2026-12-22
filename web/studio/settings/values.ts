// The settings by the place they have in the file: `start.login`.
import type { Settings } from "../../formats/types.ts";
import { orNone, put } from "../files/fields.ts";

type Any = Record<string, unknown>;

export function valueAt(doc: Settings, path: string): unknown {
  let at: unknown = doc;
  for (const key of path.split(".")) at = (at as Any | undefined)?.[key];
  return at;
}

function within(of: Any, [key = "", ...rest]: string[], value: unknown): Any {
  return put(of, key, rest.length === 0 ? value : orNone(within((of[key] ?? {}) as Any, rest, value)));
}

/** With this in it. Undefined takes it out, and what it was in when nothing else is there. */
export const withValue = (doc: Settings, path: string, value: unknown): Settings =>
  within(doc as unknown as Any, path.split("."), value) as unknown as Settings;
