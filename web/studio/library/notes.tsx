import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { forgetFailed, useAdding } from "./adding.ts";
import { forget, takeBack, useDeleted } from "./deleted.ts";
import styles from "./notes.module.css";
import { count } from "./words.ts";

/** What was just done here: files on their way, those that can't be added, and those that can be taken back. */
export function Notes() {
  const { left, all, failed } = useAdding();
  const deleted = useDeleted();
  if (left === 0 && failed.length === 0 && deleted.length === 0) return null;
  return (
    <div className={styles.notes}>
      {left > 0 && <Note kind="status">{all === 1 ? "Adding it…" : `Adding ${all - left + 1} of ${all}…`}</Note>}
      {failed.length > 0 && (
        <Note kind="alert">
          <b>{failed.length === 1 ? "This wasn't added:" : `${failed.length} files weren't added:`}</b>
          <ul className={styles.failed}>
            {failed.map(({ id, name, why }) => (
              <li key={id}>
                <b>{name}</b> {why}
              </li>
            ))}
          </ul>
          <Button onClick={forgetFailed}>All right</Button>
        </Note>
      )}
      {deleted.map((batch) => {
        const [first] = batch.files;
        const what = batch.files.length === 1 ? first?.name : count(batch.files.length, "file");
        return (
          <Note key={batch.id} kind={batch.why ? "alert" : "status"}>
            <span>
              {batch.why
                ? `${what} can't be taken back: ${batch.why}`
                : `${what} ${batch.files.length === 1 ? "is" : "are"} deleted.`}
            </span>
            <Buttons>
              <Button icon="undo" onClick={() => void takeBack(batch)}>
                {batch.files.length === 1 ? "Take it back" : "Take them back"}
              </Button>
              <Button kind="bare" icon="close" tip={`Hide: ${what}`} onClick={() => forget(batch.id)} />
            </Buttons>
          </Note>
        );
      })}
    </div>
  );
}
