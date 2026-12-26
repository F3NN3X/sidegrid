import { useEffect, useMemo, useState } from "react";
import type { Source } from "../../../engine/source.ts";
import type { WireValue } from "../../../formats/types.ts";
import { sourceOf } from "../../draw/source.ts";
import { say } from "../../frame/messages.tsx";

/** What the screen is tried with. It is never kept, and no display hears of it. */
export type Trying = "now" | "nothing" | "long" | "top";

export const TRYING: readonly { value: Trying; title: string }[] = [
  { value: "now", title: "Values as they are now" },
  { value: "nothing", title: "Nothing there" },
  { value: "long", title: "Very long names" },
  { value: "top", title: "Everything at its top" },
];

export const titleOf = (trying: Trying) => TRYING.find(({ value }) => value === trying)?.title ?? "";

type MadeUp = typeof import("./made-up.ts");

/** What the screen is drawn with. `name`: the screen's, such as `mine/desk`. Until the made-up values are there it is as it was. */
export function useSource(name: string, trying: Trying, known: readonly WireValue[]): Source {
  const base = useMemo(() => sourceOf(name, true), [name]);
  const [madeUp, setMadeUp] = useState<MadeUp>();
  const isWanted = trying !== "now" && !madeUp;
  useEffect(() => {
    if (!isWanted) return;
    let isOver = false;
    import("./made-up.ts").then(
      (found) => isOver || setMadeUp(found),
      () => isOver || say("The made-up values can't be loaded now. These are the values of now."),
    );
    return () => {
      isOver = true;
    };
  }, [isWanted]);
  return useMemo(
    () => (trying === "now" || !madeUp ? base : madeUp.tried(base, known, trying)),
    [base, trying, known, madeUp],
  );
}
