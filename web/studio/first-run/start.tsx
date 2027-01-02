import type { Screen, ThemeChoice } from "../../formats/types.ts";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import type { Arranged } from "../draw/arrange/arrange.ts";
import type { Start } from "../draw/arrange/make.ts";
import { ArrangeNotes } from "../draw/arrange/notes.tsx";
import { Picture } from "../draw/picture.tsx";
import { MINE } from "../files/whole.ts";
import { Starts } from "../pick/screen/starts.tsx";
import { Themes } from "../pick/theme/themes.tsx";
import styles from "./first-run.module.css";

const wornBy = (theme: ThemeChoice) => (typeof theme === "string" ? theme : theme.use);

interface Props {
  around: Around;
  starts: readonly Start[];
  widgets: Readonly<Record<string, unknown>>;
  size: Screen["size"];
  start: Start | undefined;
  /** The one that is offered first. */
  usual: string;
  found: Arranged | { why: string } | undefined;
  onFrom: (name: string) => void;
  theme: string | undefined;
  onTheme: (name: string) => void;
}

export function StartWith({ around, starts, widgets, size, start, usual, found, onFrom, theme, onTheme }: Props) {
  const { width, height } = size;
  const worn = theme ?? (found && "screen" in found ? wornBy(found.screen.theme) : "sidegrid/classic");
  return (
    <>
      <Starts
        {...{ starts, widgets, width, height }}
        known={around.known}
        legend="Match display size"
        first={usual}
        value={start?.name ?? ""}
        onValue={onFrom}
      />
      {found &&
        ("why" in found ? <Note kind="alert">{found.why}</Note> : <ArrangeNotes found={found} widgets={widgets} />)}
      {around.themes.size > 1 && (
        <section>
          <h3>Theme</h3>
          <Themes
            isBelow
            themes={around.themes}
            known={around.known}
            shown={{ use: worn }}
            worn={worn}
            onTheme={onTheme}
          />
        </section>
      )}
    </>
  );
}

/** It is made once: whoever comes back here sees it, and changes it in Edit. */
export function Made({ id, around }: { id: string; around: Around }) {
  const doc = around.screens.get(MINE + id)?.doc;
  return (
    <>
      {doc && <Picture className={styles.made} name={MINE + id} screen={doc} isLive />}
      <p className={styles.dim}>
        Screen created. Change widgets and themes in Edit or create another screen in Screens.
      </p>
    </>
  );
}
