import { useMemo } from "react";
import type { Actions } from "../../formats/types";
import type { Scope } from "../scope";
import type { Fingers } from "./fingers";
import { type Does, Key } from "./key";
import { deedOf } from "./run";

type Reached = (node: Element | null) => undefined | (() => void);

/** One of several for the same node. */
export const both =
  <N extends Element>(...refs: (((node: N | null) => undefined | (() => void)) | undefined)[]) =>
  (node: N | null) => {
    if (!node) return undefined;
    const ends = refs.map((ref) => ref?.(node));
    return () => {
      for (const end of ends) end?.();
    };
  };

const keys = new WeakMap<Element, Key>();

/**
 * For the ref of what can be touched. A node that is only drawn again keeps its key, and what that says. `of` is what it is for: with
 * anything else of it, it is another key in the same place.
 */
export function touches(fingers: Fingers, does: Does, of: unknown[] = [does]): Reached {
  return (node) => {
    if (!node) return undefined;
    const key = keys.get(node) ?? new Key(node, fingers);
    keys.set(node, key);
    key.open(does, of);
    const leave = fingers.add(node, key);
    return () => {
      leave();
      // It can be the same node again in a moment.
      queueMicrotask(() => key.does === does && !node.isConnected && key.close());
    };
  };
}

/** What makes a node something that can be touched, when it does anything. */
export function useTouched({ tap, hold }: { tap?: Actions; hold?: Actions }, scope: Scope, title?: string) {
  return useMemo(() => {
    if (!deedOf(tap, scope) && !deedOf(hold, scope)) return undefined;
    const does = { tap: () => deedOf(tap, scope, title), hold: () => deedOf(hold, scope, title) };
    return {
      ref: touches(scope.fingers, does, [scope.names, JSON.stringify([tap, hold])]),
      props: { role: "button", tabIndex: 0 },
    };
  }, [scope, tap, hold, title]);
}
