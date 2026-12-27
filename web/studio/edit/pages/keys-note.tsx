import { type ReactNode, useEffect, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Segments } from "../../../ui/segments.tsx";
import type { Editing } from "../editing.ts";
import { ON } from "../pinned/commands.ts";
import styles from "./groups.module.css";
import { groupRailOf, type KeysAt, keysAt, setKeysAt } from "./groups.ts";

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
  return (
    <Segments label={label} options={PLACES} value={at} onValue={(to) => to !== at && file.change(setKeysAt(to))} />
  );
}

interface Told {
  words: string;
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
  if (told && !groupRailOf(edit.screen)) setTold(undefined);
  if (!told) return undefined;
  return (
    <section data-keys-note data-over={isAll || undefined} className={styles.note} aria-label="Keys of the group">
      <Icon name="info" />
      <div>
        <p>{told.words}</p>
        <p>
          {at === "none"
            ? "There are no keys to switch between its pages. A swipe still comes to them."
            : `The keys to switch between its pages are ${at ? ON[at] : "on the page"}.${at === told.came ? told.why : ""}`}
        </p>
        <KeysPlace edit={edit} label="Where the keys of the group are" />
      </div>
      <Button kind="bare" icon="close" tip="Close" onClick={() => setTold(undefined)} />
    </section>
  );
}
