import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import styles from "./deleted-notes.module.css";

interface Props<T> {
  all: readonly T[];
  onBack: (one: T) => void;
  onClose: (one: T) => void;
}

/** What was deleted in this window, each to take back. */
export function DeletedNotes<T extends { id: string; title: string; version: string }>({
  all,
  onBack,
  onClose,
}: Props<T>) {
  if (all.length === 0) return null;
  return (
    <Note kind="status">
      <ul className={styles.all}>
        {all.map((one) => (
          <li key={`${one.id} ${one.version}`}>
            <span>“{one.title}” is deleted.</span>
            <Buttons>
              <Button icon="undo" aria-label={`Take it back: ${one.title}`} onClick={() => onBack(one)}>
                Take it back
              </Button>
              <Button kind="bare" aria-label={`Close: ${one.title}`} onClick={() => onClose(one)}>
                Close
              </Button>
            </Buttons>
          </li>
        ))}
      </ul>
    </Note>
  );
}
