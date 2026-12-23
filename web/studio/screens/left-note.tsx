import type { WireDisplay } from "../../formats/types.ts";
import { Note } from "../../ui/note.tsx";
import { PAGE } from "../pick/display/let-in.tsx";
import styles from "./cards.module.css";

interface Props {
  displays: readonly WireDisplay[];
  /** The ids of those that are a window of the app: that opens again by itself. */
  windows: ReadonlySet<string>;
  others: boolean;
}

/** Why displays have to be let in again though nobody sent them away, and how. */
export function LeftNote({ displays, windows, others }: Props) {
  const left = displays.filter(({ id, paired, left }) => !paired && left !== undefined && !windows.has(id));
  if (left.length === 0) return null;
  const now = Number(location.port);
  const before = left.find((display) => display.left !== now)?.left;
  const why = before
    ? `Sidegrid is at port ${now} now, and was at port ${before} before`
    : "Another program had Sidegrid's port for a while";
  const who = left.length === 1 ? "1 display has" : `${left.length} displays have`;
  return (
    <div className={styles.left}>
      <Note>
        <p>
          {why}. For your safety {who} to be let in again: open <code>{PAGE}</code> there
          {others && ", or with this PC's name on another device"}, choose the display here, press “Let in again”, and
          type in the code that it shows.
        </p>
      </Note>
    </div>
  );
}
