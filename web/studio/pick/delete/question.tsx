import type { WireUse } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Around } from "../../draw/around.ts";
import { unsureOf } from "../../draw/used.ts";
import { Uses } from "../../draw/uses.tsx";

interface Props {
  title: string;
  around: Around;
  uses: readonly WireUse[];
  /** What becomes of those. */
  say: string;
  /** What else goes. */
  more?: string;
  onYes: () => void;
  onNo: () => void;
}

/** Asked before a widget or a theme goes that a screen has: where that is. */
export function DeleteQuestion({ title, around, uses, say, more, onYes, onNo }: Props) {
  const unsure = unsureOf(around);
  return (
    <Dialog
      title={`Delete ${title}?`}
      onClose={onNo}
      foot={
        <>
          <Button onClick={onNo}>Keep</Button>
          <Button kind="bad" onClick={onYes}>
            Delete
          </Button>
        </>
      }
    >
      {uses.length > 0 && (
        <>
          <p>{say}</p>
          <Uses uses={uses} />
        </>
      )}
      {unsure.length > 0 && (
        <Note kind="alert">
          These can't be read now, so nobody knows if they have it:
          <Uses uses={unsure} />
        </Note>
      )}
      {more && <p>{more}</p>}
      <p>You can take it back here, as long as this window is open.</p>
    </Dialog>
  );
}
