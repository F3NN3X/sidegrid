import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Note } from "../../ui/note.tsx";
import { Uses } from "../draw/uses.tsx";
import styles from "./delete-question.module.css";
import type { File } from "./files.ts";
import type { Unsure } from "./groups.ts";
import { count } from "./words.ts";

interface Props {
  files: File[];
  unsure: Unsure;
  /** They were to be deleted, and something else uses them by now. */
  isAgain: boolean;
  isBusy: boolean;
  onYes: () => void;
  onNo: () => void;
}

/** Asked before something goes that is used: where that is. */
export function DeleteQuestion({ files, unsure, isAgain, isBusy, onYes, onNo }: Props) {
  const used = files.filter(({ uses }) => uses.length > 0);
  const others = files.length - used.length;
  const [first] = files;
  const fonts = used.filter(({ kind }) => kind === "font").length;
  const what = files.length === 1 ? first?.name : count(files.length, "file");
  return (
    <Dialog
      title={`Delete ${what}?`}
      onClose={onNo}
      foot={
        <>
          <Button onClick={onNo}>Cancel</Button>
          <Button kind="bad" disabled={isBusy} onClick={onYes}>
            Delete
          </Button>
        </>
      }
    >
      {isAgain && <Note kind="alert">Usage changed. Review the updated list before deleting.</Note>}
      {used.length > 0 && (
        <p>
          {used.length === 1 ? "Used in" : "Used in"}{" "}
          {fonts === used.length
            ? "Text will use the theme font until you choose another."
            : fonts > 0
              ? "Deleted fonts revert to the theme font. Other missing assets leave blank spaces until replaced."
              : "These areas will stay blank until you choose replacements."}
        </p>
      )}
      {used.map((file) => (
        <section key={file.name} className={styles.file}>
          {files.length > 1 && <h3>{file.name}</h3>}
          <Uses uses={file.uses} />
        </section>
      ))}
      {used.length > 0 && others > 0 && <p>Nothing uses the other {others === 1 ? "one" : others}.</p>}
      {unsure.length > 0 && (
        <Note kind="alert">
          These can't be read now, so nobody knows if they use {files.length === 1 ? "it" : "them"}:
          <Uses uses={unsure} />
        </Note>
      )}
      <p className={styles.after}>
        You can take {files.length === 1 ? "it" : "them"} back here, as long as this window is open.
      </p>
    </Dialog>
  );
}
