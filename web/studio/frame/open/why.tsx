import list from "../../../ui/list.module.css";
import { Note } from "../../../ui/note.tsx";
import type { Said } from "./offer.ts";

/** Why something can't be opened, and what is wrong in it. */
export function Why({ said }: { said: Said }) {
  return (
    <Note kind="alert">
      <p>{said.say}</p>
      {said.problems.length > 0 && (
        <details>
          <summary>Problem details</summary>
          <ul className={list.told}>
            {[...new Set(said.problems)].map((problem) => (
              <li key={problem}>{problem}</li>
            ))}
            {said.more > 0 && <li>And {said.more} more.</li>}
          </ul>
        </details>
      )}
    </Note>
  );
}
