import { type KeyboardEvent, useMemo } from "react";
import type { Actions } from "../../formats/types";
import type { Scope } from "../scope";

const press = (act: () => void) => (event: KeyboardEvent) => {
  if (event.key !== "Enter" && event.key !== " ") return;
  event.preventDefault();
  act();
};

/** What makes a node something that can be touched, when it does anything. */
export function usePressed(tap: Actions | undefined, scope: Scope) {
  const act = useMemo(() => scope.touch(tap), [scope, tap]);
  return act && { role: "button", tabIndex: 0, onClick: act, onKeyDown: press(act) };
}
