import { type ComponentProps, useState } from "react";
import { useFormAround } from "../form/around.tsx";
import { Draft } from "../form/draft.tsx";
import { isWhole, wrongIn } from "./braces.ts";

/** A line of text that can have values in braces. As long as they don't fit it is only here, and all else is saved. */
export function Template(props: Omit<ComponentProps<typeof Draft>, "wrong">) {
  const { names } = useFormAround();
  // Of most settings nobody says more than that they are there.
  const isThere = (name: string) =>
    names.about(name) !== undefined ||
    (name.startsWith("set.") && Object.hasOwn(names.settings(), name.slice("set.".length)));
  return <Draft {...props} wrong={(typed) => wrongIn(typed, isThere)} />;
}

/** Whether it brings what a value is and did so when it was first drawn. What is typed since then stays a field. */
export function useKept(value: unknown): boolean {
  const isNow = isWhole(value);
  const [isKept, setKept] = useState(isNow);
  if (isKept && !isNow) setKept(false);
  return isKept && isNow;
}
