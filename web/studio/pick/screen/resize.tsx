// The size of a screen that there is already: it is arranged anew for that size, and stays the same screen on the displays that show it.
import { type FormEvent, useDeferredValue, useId, useMemo, useState } from "react";
import type { Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { type Arranged, arrange } from "../../draw/arrange/arrange.ts";
import { ArrangeNotes } from "../../draw/arrange/notes.tsx";
import { Small } from "../../draw/small.tsx";
import type { Change } from "../../files/document.ts";
import { useFile } from "../../files/use.ts";
import { MINE } from "../../files/whole.ts";
import { say } from "../../frame/messages.tsx";
import styles from "./screen.module.css";
import { monitorsOf, OTHER, type Size, Sizes, useMonitors, usualOf } from "./sizes.tsx";

type Sides = Omit<Size, "title">;
const isSame = (one: Sides, other: Sides) => one.width === other.width && one.height === other.height;
const words = ({ width, height }: Sides) => `${width} × ${height}`;

/** The monitor whose shape is nearest to that of the screen, of those that have another size. */
function nearest<T extends Sides>(monitors: readonly T[], size: Sides): T | undefined {
  const off = (one: Sides) => Math.abs(Math.log(one.width / one.height / (size.width / size.height)));
  return monitors.filter((one) => !isSame(one, size)).toSorted((a, b) => off(a) - off(b))[0];
}

interface Props {
  id: string;
  widgets: Readonly<Record<string, unknown>>;
  /** The names of the displays that show it now. */
  shownOn: readonly string[];
  /** The size to begin with. Left out: that of the monitor it is most like. */
  first?: Sides;
  onClose: () => void;
  onDone?: () => void;
}

export function ResizeScreen({ id, widgets, shownOn, first, onClose, onDone }: Props) {
  const { doc, file } = useFile("screens", id);
  const monitors = useMonitors();
  const sizes = [...monitorsOf(monitors), ...usualOf(monitors)];
  const [chosen, setChosen] = useState(first && OTHER);
  const [own, setOwn] = useState<Sides | undefined>(first);
  const [said, setSaid] = useState("");
  const [isBusy, setBusy] = useState(false);
  const form = useId();

  const typed = own ?? doc?.size ?? { width: 1280, height: 720 };
  // None until the monitors are known, or one that is chosen before that would go over to another.
  const usual = monitors && doc && (nearest(monitorsOf(monitors), doc.size)?.id ?? OTHER);
  const on = chosen ?? usual;
  const { width, height } = sizes.find((one) => one.id === on) ?? typed;
  // While a size is typed the pictures come after it.
  const [wide, high] = [useDeferredValue(width), useDeferredValue(height)];
  const isNew = doc !== undefined && !isSame(doc.size, { width: wide, height: high });
  /** With the size it has it is there as it is, so little moves when another one is chosen. */
  const found = useMemo((): Arranged | { why: string } | undefined => {
    if (!doc || !isNew) return doc && { screen: doc, split: [], small: [] };
    return arrange(doc, { width: wide, height: high }, widgets);
  }, [doc, isNew, wide, high, widgets]);
  if (!doc || !found) return null;
  /** While it is saved it can't be called back: closing would only hide that. */
  const close = () => isBusy || onClose();
  const isSplit = !("why" in found) && found.split.length > 0;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const size = { width, height };
    // What stands under the sizes says why not.
    if (isBusy || isSame(doc.size, size) || "why" in arrange(doc, size, widgets)) return;
    setBusy(true);
    setSaid("");
    // It can be another one by the time it is saved.
    const change: Change<Screen> = (now) => {
      const again = arrange(now, size, widgets);
      return "why" in again ? undefined : again.screen;
    };
    const made = file.change(change, { isWhole: true });
    const isSaved = await made.save();
    const { is, why } = file.state();
    if (!isSaved && is === "refused") {
      made.takeBack();
      setBusy(false);
      return setSaid(`Its size stays as it was: ${why}`);
    }
    say(
      isSaved
        ? `“${doc.title}” is ${words(size)} now. Undo in Edit takes it back.`
        : `“${doc.title}” gets its new size as soon as it can be saved.`,
    );
    onClose();
    onDone?.();
  };
  return (
    <Dialog
      isWide
      title={`Change the size of “${doc.title}”`}
      help="first-screen"
      onClose={close}
      foot={
        <>
          <Button onClick={onClose} disabled={isBusy}>
            Cancel
          </Button>
          {/* A size that is typed is known when its field is left, so this isn't off until then: the press would be lost. */}
          <Button kind="main" type="submit" form={form} disabled={isBusy || !monitors}>
            Change the size
          </Button>
        </>
      }
    >
      <form id={form} className={styles.resize} onSubmit={submit}>
        <p>
          {isBusy
            ? "Its new size is being saved."
            : `It is ${words(doc.size)} now. Its widgets are arranged for the new size, and none is left out.`}
          {!isBusy &&
            shownOn.length > 0 &&
            ` ${shownOn.join(", ")} ${shownOn.length === 1 ? "shows" : "show"} it at once.`}
        </p>
        <Sizes
          legend="New size"
          sizes={sizes}
          value={on}
          onValue={setChosen}
          own={typed}
          onOwn={(next) => setOwn(next(typed))}
        />
        {said && <Note kind="alert">{said}</Note>}
        {!isNew && on && !isBusy && <Note>It has this size already.</Note>}
        {"why" in found ? (
          <Note kind="alert">{found.why}</Note>
        ) : (
          <>
            <ArrangeNotes found={found} widgets={widgets} />
            {isSplit && shownOn.length > 0 && (
              <Note>
                A display that is kept on one page, or can't turn pages, doesn't come to the new ones by itself.
              </Note>
            )}
            <ul className={high > wide ? `${styles.after} ${styles.upright}` : styles.after}>
              {found.screen.pages.map((page) => (
                <li key={page.id}>
                  <Small name={MINE + id} screen={found.screen} page={page.id} />
                  <span>{page.title}</span>
                </li>
              ))}
            </ul>
          </>
        )}
      </form>
    </Dialog>
  );
}
