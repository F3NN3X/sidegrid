// What several fingers do on the whole display, as the user set it: whatever page is shown, and wherever on it they come down.
import { useEffect } from "react";
import type { Actions, Gestures as Given } from "../../formats/types";
import type { Deed } from "../actions/key";
import { Marks } from "../actions/marks";
import { deedOf } from "../actions/run";
import type { Gesture } from "../actions/strokes";
import type { Scope } from "../scope";
import type { Went } from "../source";
import { type Reads, useOwnScope } from "./scope";

/** How long it is said why one came to nothing, in ms. */
const STAYS = 5000;
const HOW = { hold: "Press and hold", twice: "Double-tap to confirm" };

/** What has to be held or touched twice is asked with a key over the page: no gesture is sure enough. */
function askFirst(actions: Actions, needs: NonNullable<Deed["needs"]>, scope: Scope, asked?: Partial<Deed>) {
  const all = typeof actions === "string" ? [] : [actions].flat();
  const titles = all.flatMap((one) => ("do" in one ? (scope.about(scope.command(one.do))?.title ?? []) : []));
  scope.opened.show({ keys: [{ title: titles.join(", "), tap: actions }], scope, title: HOW[needs], asked });
}

export function Gestures({ given, ...reads }: Reads & { given: Given }) {
  const scope = useOwnScope("gestures", reads);
  useEffect(() => {
    const { fingers, opened } = scope;
    let marks: Marks | undefined;
    let [isRunning, isOver] = [false, false];
    const run = async (deed: Deed, actions: Actions) => {
      isRunning = true;
      const went: Went = await deed.run(false).catch((error) => {
        console.error("A gesture came to nothing:", error);
        return { isDone: false, why: "Action unavailable. Check its settings in Studio." };
      });
      isRunning = false;
      if (went.isDone || isOver) return;
      // A step of a scene has to be confirmed, and only the server knew that.
      if (went.asks) {
        const [needs, run, lines] = [went.asks, went.again ?? deed.run, went.why?.split("\n") ?? []];
        // The first line of a hold only says that it is one.
        const ask = lines.slice(needs === "hold" ? 1 : 0).join("\n") || undefined;
        return askFirst(actions, needs, scope, { needs, run, ask });
      }
      if (!fingers.layer) return;
      marks = new Marks(fingers.layer, fingers);
      marks.say(went.why ?? "Action failed. Check the connection.", true, STAYS);
    };
    const does = ({ fingers: count, way }: Gesture) => {
      const ways: Partial<Record<Gesture["way"], Actions>> | undefined = given[count];
      const actions = ways?.[way];
      const deed = deedOf(actions, scope);
      if (!actions || !deed) return false;
      // More keys or a question lie over the page: first those.
      if (opened.panel || isRunning) return true;
      marks?.clear();
      if (deed.needs) askFirst(actions, deed.needs, scope);
      else void run(deed, actions);
      return true;
    };
    fingers.does = does;
    return () => {
      isOver = true;
      marks?.clear();
      if (fingers.does === does) fingers.does = undefined;
    };
  }, [given, scope]);
  return null;
}
