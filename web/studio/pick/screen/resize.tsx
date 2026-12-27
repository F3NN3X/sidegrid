// The size of a screen that there is already. Its widgets keep their places or are arranged anew, and it stays the same screen on the displays
// that show it.
import { type FormEvent, useDeferredValue, useId, useMemo, useState } from "react";
import type { Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { type Arranged, arrange, keep } from "../../draw/arrange/arrange.ts";
import { ArrangeNotes, titleIn } from "../../draw/arrange/notes.tsx";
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

const HOW = [
  { value: "keep", title: "Keep their places" },
  { value: "arrange", title: "Arrange them anew" },
] as const;
type How = (typeof HOW)[number]["value"];

/** How far one shape is from another: 0 is the same. */
const off = (one: Sides, other: Sides) => Math.abs(Math.log(one.width / one.height / (other.width / other.height)));
/** Up to here a screen looks right as it lies: from 16:9 to 21:9 is less, and an upright one far more. */
const NEAR = Math.log(1.5);

const made = (how: How, doc: Screen, size: Sides, widgets: Readonly<Record<string, unknown>>) =>
  how === "keep" ? keep(doc, size, widgets) : arrange(doc, size, widgets);

/** The monitor whose shape is nearest to that of the screen, of those that have another size. */
function nearest<T extends Sides>(monitors: readonly T[], size: Sides): T | undefined {
  return monitors.filter((one) => !isSame(one, size)).toSorted((a, b) => off(a, size) - off(b, size))[0];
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
  const [asked, setHow] = useState<How>();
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
  const usualHow = doc && off(doc.size, { width, height }) > NEAR ? "arrange" : "keep";
  const how = asked ?? usualHow;
  /** With the size it has it is there as it is, so little moves when another one is chosen. */
  const found = useMemo((): Arranged | { why: string } | undefined => {
    if (!doc || !isNew) return doc && { screen: doc, split: [], small: [] };
    return made(how, doc, { width: wide, height: high }, widgets);
  }, [doc, isNew, how, wide, high, widgets]);
  if (!doc || !found) return null;
  /** While it is saved it can't be called back: closing would only hide that. */
  const close = () => isBusy || onClose();
  const isSplit = !("why" in found) && found.split.length > 0;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const size = { width, height };
    // What stands under the sizes says why not.
    if (isBusy || isSame(doc.size, size) || "why" in made(how, doc, size, widgets)) return;
    setBusy(true);
    setSaid("");
    // It can be another one by the time it is saved.
    const change: Change<Screen> = (now) => {
      const again = made(how, now, size, widgets);
      return "why" in again ? undefined : again.screen;
    };
    const step = file.change(change, { isWhole: true });
    const isSaved = await step.save();
    const { is, why } = file.state();
    if (!isSaved && is === "refused") {
      step.takeBack();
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
          {isBusy ? "Its new size is being saved." : `It is ${words(doc.size)} now.`}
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
        <div className={styles.how}>
          <span>Its widgets</span>
          <Segments label="Its widgets" options={HOW} value={how} onValue={setHow} />
          <p>
            {how === "keep"
              ? "Each has the same cells as now, and those are larger or smaller."
              : "They get new places and sizes where the new shape asks for it, and none is left out."}
          </p>
        </div>
        {said && <Note kind="alert">{said}</Note>}
        {!isNew && on && !isBusy && <Note>It has this size already.</Note>}
        {"why" in found ? (
          <Note kind="alert">{found.why}</Note>
        ) : (
          <>
            {how === "arrange" ? (
              <ArrangeNotes found={found} widgets={widgets} />
            ) : (
              found.small.length > 0 && (
                <Note>{`${found.small.map((card) => titleIn(widgets, card)).join(", ")} would have too little room.`}</Note>
              )
            )}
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
