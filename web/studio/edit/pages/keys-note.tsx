import { type ReactNode, useEffect, useState } from "react";
import type { Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Segments } from "../../../ui/segments.tsx";
import type { Editing } from "../editing.ts";
import { ON } from "../pinned/commands.ts";
import styles from "./groups.module.css";
import { groupRailOf, isShared, type KeysAt, keysAt, setKeysAt } from "./groups.ts";

/** The side they usually come to is first. */
const PLACES: readonly { value: KeysAt; title: string }[] = [
  { value: "right", title: "Right" },
  { value: "left", title: "Left" },
  { value: "top", title: "Top" },
  { value: "bottom", title: "Bottom" },
  { value: "none", title: "No keys" },
];

/** On which edge the keys of the groups are, or that there are none. */
export function KeysPlace({ edit: { file, screen }, label }: { edit: Editing; label?: string }) {
  const at = keysAt(screen);
  // A rail with other things on it is moved where it is changed.
  const places = sharedWords(screen) ? PLACES.filter(({ value }) => value === at || value === "none") : PLACES;
  return (
    <Segments label={label} options={places} value={at} onValue={(to) => to !== at && file.change(setKeysAt(to))} />
  );
}
/** What is to know when other things are on the rail of the keys too. */
export function sharedWords(screen: Screen): string | undefined {
  const rail = groupRailOf(screen);
  if (!rail || rail.off || !isShared(rail)) return undefined;
  return "Other things are on this rail too. No keys takes only the keys of the groups off it. To move the whole rail, choose it under Pinned.";
}

interface Told {
  /** What came of it for the pages, as the screen is now. Empty: none of them is in a group any more. */
  words: (now: Screen) => string;
  /** Why they aren't where they usually are. */
  why: string;
  /** Where they came. */
  came: KeysAt;
}
let tell: (told: Told) => void = () => {};
/** Says that the keys of the groups came by themselves. */
export const tellKeys = (told: Told) => tell(told);

/** What stands under the row of pages until it is closed, or with `isAll` over all pages. With an undo it goes, as what it is about is gone. */
export function useKeysNote(edit: Editing, isAll: boolean): ReactNode {
  const [told, setTold] = useState<Told>();
  useEffect(() => {
    tell = setTold;
    return () => {
      tell = () => {};
    };
  }, []);
  const at = keysAt(edit.screen);
  const words = told?.words(edit.screen);
  const shared = sharedWords(edit.screen);
  // For good: what comes back later is told anew.
  if (told && (!words || !groupRailOf(edit.screen))) setTold(undefined);
  if (!told || !words) return undefined;
  return (
    <section data-keys-note data-over={isAll || undefined} className={styles.note} aria-label="Keys of the group">
      <Icon name="info" />
      <div>
        <p>{words}</p>
        <p>
          {at === "none"
            ? "There are no keys to switch between its pages. A swipe still comes to them."
            : `The keys to switch between its pages are ${at ? ON[at] : "on the page"}.${at === told.came ? told.why : ""}`}
        </p>
        {shared && <p>{shared}</p>}
        <KeysPlace edit={edit} label="Where the keys of the group are" />
      </div>
      <Button kind="bare" icon="close" tip="Close" onClick={() => setTold(undefined)} />
    </section>
  );
}
