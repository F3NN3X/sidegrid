import { useRef, useState } from "react";
import type { Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Menu, type MenuItem } from "../../../ui/menu.tsx";
import type { Change, Doc, State } from "../../files/document.ts";
import { go } from "../../frame/address.ts";
import { InTop } from "../../frame/top.tsx";
import { Rename } from "../rename.tsx";
import styles from "./line.module.css";
import { Saved } from "./saved.tsx";

/** As long as the name of a screen can be. */
const LONGEST = 60;

const rename =
  (title: string): Change<Screen> =>
  (doc) => ({ ...doc, title });

interface Props {
  id: string;
  state: State<Screen>;
  file: Doc<Screen>;
  screen: Screen;
  /** The id of the page that is shown. */
  page: string;
  /** The user's screens, by id. */
  screens: { id: string; title: string }[];
  onGo: (page: string, card?: string) => void;
  onTurn: (to: "undo" | "redo") => void;
}

/** Where the user is, and a way to another screen or page. */
function Where({ id, file, screen, page, screens }: Omit<Props, "state" | "onGo" | "onTurn">) {
  const { title, size, grid, pages } = screen;
  const [by, setBy] = useState<Element>();
  const [isNamed, setNamed] = useState(false);
  /** Whether it was open when it was pressed: the press has closed it by then. */
  const was = useRef(false);
  const isRenamed = useRef(false);
  const items: MenuItem[] = [
    ...screens.map((one) => ({
      id: `screen ${one.id}`,
      title: one.id === id ? title : one.title,
      on: one.id === id,
      onChoose: () => one.id !== id && go("edit", one.id),
    })),
    "line",
    ...pages.map((one) => ({
      id: `page ${one.id}`,
      title: one.title,
      on: one.id === page,
      onChoose: () => go("edit", id, one.id),
    })),
  ];
  if (isNamed)
    return (
      <Rename
        label="Name of the screen"
        title={title}
        longest={LONGEST}
        className={styles.name}
        onName={(next) => file.change(rename(next))}
        onEnd={(byKey) => {
          isRenamed.current = byKey;
          setNamed(false);
        }}
      />
    );
  return (
    <>
      <h1 className={styles.title}>
        <button
          ref={(button) => {
            if (button && isRenamed.current) button.focus();
            isRenamed.current = false;
          }}
          type="button"
          className={styles.where}
          aria-haspopup="menu"
          aria-expanded={by !== undefined}
          data-tip="Another screen or page"
          onPointerDown={() => {
            was.current = by !== undefined;
          }}
          onClick={(event) => {
            if (!was.current) setBy(event.currentTarget);
            was.current = false;
          }}
        >
          <b>{title}</b>
          <small>{`${size.width} × ${size.height} · ${grid.columns} × ${grid.rows} cells`}</small>
        </button>
      </h1>
      <Button kind="bare" icon="edit" tip="Rename the screen" onClick={() => setNamed(true)} />
      {by && <Menu label="Screens and pages" by={by} items={items} onClose={() => setBy(undefined)} />}
    </>
  );
}

/** Edit's part of the top line. */
export function Line({ state, onGo, onTurn, ...where }: Props) {
  const { file, screen, id } = where;
  return (
    <InTop>
      <Button kind="bare" className={styles.screens} onClick={() => go("screens")}>
        Screens
      </Button>
      <span className={styles.next}>
        <Icon name="right" />
      </span>
      <Where {...where} />
      <span className={styles.space} />
      {state.hasOld && (
        <div className={styles.old} role="alert">
          <span>Unsaved work from before</span>
          <Button
            tip="It is put on this screen as it is now, where nobody changed it since. Ctrl+Z takes it back"
            onClick={() => file.takeOld()}
          >
            Put it back
          </Button>
          <Button kind="bare" onClick={() => file.dropOld()}>
            Drop it
          </Button>
        </div>
      )}
      <Saved state={state} screen={state.checked ?? screen} name={`mine/${id}`} onGo={onGo} />
      <Button kind="bare" icon="undo" tip="Undo (Ctrl+Z)" disabled={!state.canUndo} onClick={() => onTurn("undo")} />
      <Button kind="bare" icon="redo" tip="Redo (Ctrl+Y)" disabled={!state.canRedo} onClick={() => onTurn("redo")} />
    </InTop>
  );
}
