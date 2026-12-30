// What can be done with the scenes. Each finds its scene by id, also when somebody else changed the others. Pure.
import type { Action, Condition, Page, Scene, SceneStep, Scenes } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { GONE, type ListChange } from "../../form/settings.ts";
import { notByItself } from "../../pick/action/itself.ts";
import { newId } from "../../pick/program/list.ts";

/** As many as the file can have, and a scene. */
export const MOST = { scenes: 100, steps: 20 };
/** The longest wait before a step, in seconds, and that of all steps together. */
export const LONGEST = { step: 60, all: 300 };
/** What there is before the first one is made. */
export const NONE: Scenes = { format: 1, scenes: [] };

export type OnScene = (scene: Scene) => Scene | undefined;

/**
 * An id that no other scene has or had, on this PC or another: a button from elsewhere and one of a scene that was deleted never run it by
 * luck.
 */
export const idOf = () => newId("scene");
/** At the end, with an id that `idOf` told before. */
export const addScene =
  (id: string, title: string): Change<Scenes> =>
  (doc) =>
    doc.scenes.length >= MOST.scenes ? undefined : { ...doc, scenes: [...doc.scenes, { id, title, steps: [] }] };

export const onScene =
  (id: string, change: OnScene): Change<Scenes> =>
  (doc) => {
    const at = doc.scenes.findIndex((one) => one.id === id);
    const next = doc.scenes[at] && change(doc.scenes[at]);
    return next && { ...doc, scenes: doc.scenes.with(at, next) };
  };

export const removeScene =
  (id: string): Change<Scenes> =>
  (doc) =>
    doc.scenes.some((one) => one.id === id) ? { ...doc, scenes: doc.scenes.filter((one) => one.id !== id) } : undefined;

/** Its steps are others, or in another order. */
export const onSteps =
  (change: ListChange): OnScene =>
  (scene) => {
    const next = change(scene.steps);
    return next === GONE || next.length > MOST.steps ? undefined : { ...scene, steps: next as Scene["steps"] };
  };

export const addStep = (action: Action) => onSteps((all) => [...all, { do: action }]);

/** In a scene that begins by itself: what can be a microphone is only muted there. */
export const muting = (action: Action): Action =>
  notByItself(action) === "microphone" && "do" in action ? { ...action, with: { ...action.with, on: true } } : action;

/** What it waits for to begin by itself. A new one goes back too, and without one nothing of that is left. */
export const onWhen =
  (when: Condition | undefined): OnScene =>
  ({ when: before, for: lasts, back, ...scene }) =>
    when === undefined
      ? scene
      : {
          ...scene,
          when,
          ...(lasts !== undefined && { for: lasts }),
          ...((before === undefined || back) && { back: true }),
        };

/** Seconds before this step, as many as are left for it. */
export function waiting(scene: Scene, at: number, wait: number | undefined): SceneStep {
  const others = scene.steps.reduce((sum, step, i) => sum + (i === at ? 0 : (step.wait ?? 0)), 0);
  const most = Math.min(LONGEST.step, Math.max(0, LONGEST.all - others));
  return put(scene.steps[at], "wait", wait ? Math.min(wait, most) || undefined : undefined);
}

/** The pages of all screens, each once, with the screens that have it: which of them is shown then nobody knows here. */
export function pagesOf(screens: Around["screens"]): Pick<Page, "id" | "title">[] {
  const all = new Map<string, { title: string; on: string[] }>();
  for (const { name, doc } of screens.values()) {
    // Those that come with Sidegrid are only to be copied.
    if (!doc || !name.startsWith("mine/")) continue;
    for (const { id, title } of doc.pages) {
      const one = all.get(id) ?? { title, on: [] };
      one.on.push(doc.title);
      all.set(id, one);
    }
  }
  return [...all].map(([id, { title, on }]) => ({
    id,
    title: `${title} (${on.length > 2 ? `${on.length} screens` : on.join(", ")})`,
  }));
}

/** Whether a display has to be there for it. */
export const needsDisplay = ({ steps }: Scene) =>
  steps.some(
    ({ do: action }) =>
      "page" in action ||
      "screen" in action ||
      ("do" in action && action.do.startsWith("screen.") && action.do !== "screen.mute"),
  );
