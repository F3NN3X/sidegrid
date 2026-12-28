import { useMemo } from "react";
import type { Swipe } from "../../formats/types";
import type { Scope } from "../scope";
import type { Went } from "../source";
import { Marks } from "./marks";
import { deedOf } from "./run";

/** How long it is said why one came to nothing, in ms. */
const STAYS = 5000;

/** For the ref of what has a swipe of its own. Of a pinned widget the word only says that it is swiped in. */
export function useSwiped(swipe: Swipe | boolean | undefined, scope: Scope) {
  return useMemo(() => {
    if (typeof swipe !== "object") return undefined;
    const holds = swipe.if === undefined ? () => true : scope.condition(swipe.if);
    return (node: Element | null) => {
      if (!node) return undefined;
      const marks = new Marks(node, scope.fingers);
      let isOver = false;
      const run = async (by: 1 | -1) => {
        const deed = deedOf(by === 1 ? swipe.left : swipe.right, scope);
        if (!deed || isOver) return;
        marks.clear();
        // Nobody holds a swipe, or does it twice to be sure.
        const no: Went = { isDone: false, why: "Swipes don't support this action." };
        const went = deed.needs ? no : await deed.run(false);
        if (!went.isDone && !isOver)
          marks.say((went.asks ? no : went).why ?? "Action failed. Check the connection.", true, STAYS);
      };
      const leave = scope.fingers.swipes(node, { isOn: () => scope.now(holds), run: (by) => void run(by) });
      return () => {
        isOver = true;
        leave();
        marks.clear();
      };
    };
  }, [swipe, scope]);
}
