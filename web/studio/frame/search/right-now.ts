// What search can do on the displays and with the alerts right now: what the status panel does.
import type { Displays, WireDisplay } from "../../../formats/types.ts";
import { mute } from "../../rules/alerts/now.ts";
import { go } from "../address.ts";
import { control, showName } from "../control.ts";
import { say } from "../messages.tsx";
import type { Thing } from "./find.ts";

const done = async (why: Promise<string | undefined>, words: string) => say((await why) ?? words);

interface Now {
  displays: readonly WireDisplay[];
  own: Displays | undefined;
  /** Undefined: nobody has said yet. */
  isMuted: boolean | undefined;
}

export function rightNow({ displays, own, isMuted }: Now): Thing[] {
  const action = (id: string, title: string, about: string | undefined, run: () => void): Thing => ({
    id: `do:${id}`,
    kind: "Do",
    title,
    about,
    run,
  });
  const onDisplays = displays
    .filter(({ connections }) => connections > 0)
    .flatMap(({ id, title, locked }) => {
      const reload = action(`reload:${id}`, "Reload display", title, () =>
        done(control({ display: id, reload: true }), `Reloading ${title}.`),
      );
      const name = action(`name:${id}`, "Identify display", title, () => void showName(id));
      // One that is held to a page has nothing to lock.
      if (own?.displays.find((one) => one.id === id)?.page) return [reload, name];
      const words = locked ? "Unlock this page" : "Lock this page";
      const lock = action(`lock:${id}`, words, title, () =>
        done(control({ display: id, lock: !locked }), `The page on ${title} is ${locked ? "unlocked" : "locked"}.`),
      );
      return [lock, reload, name];
    });
  const touch = displays.map(({ id, title }) => ({
    ...action(`touch:${id}`, "Set up touch", title, () => go("screens", "display", id, "set-up")),
    more: "touchscreen finger calibrate setup",
  }));
  const isAny = displays.some(({ connections }) => connections > 0);
  const names = action("names", "Identify displays", undefined, () => void showName());
  onDisplays.push(...(isAny ? [names] : []), ...touch);
  if (isMuted === undefined) return onDisplays;
  const quiet = isMuted
    ? action("unmute", "Unmute alerts", undefined, () => done(mute(false), "Alerts unmuted."))
    : action("mute", "Mute alerts for an hour", undefined, () => done(mute(60), "The alerts are muted for an hour."));
  return [...onDisplays, quiet];
}
