// Fields of a document that come and go: what is as it comes isn't in the file.

/** Without the field when it is undefined. */
export function put<T extends object, K extends keyof T>(of: T, key: K, value: T[K] | undefined): T {
  if (value !== undefined) return { ...of, [key]: value };
  const { [key]: _, ...rest } = of;
  return rest as T;
}

/** Undefined when nothing is in it. */
export const orNone = <T extends object>(of: T): T | undefined => (Object.keys(of).length > 0 ? of : undefined);
