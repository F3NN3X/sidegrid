import { useRef, useState } from "react";
import type { Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Icon } from "../../../ui/icon.tsx";
import type { MenuItem } from "../../../ui/menu.tsx";
import styles from "../../draw/line.module.css";
import { Saved } from "../../draw/saved.tsx";
import { At, Old } from "../../draw/where.tsx";
import type { Change, Doc, State } from "../../files/document.ts";
import { go } from "../../frame/address.ts";
import { FileMenu } from "../../frame/export/file-menu.tsx";
import { keysOf } from "../../frame/keys/list.ts";
import { say } from "../../frame/messages.tsx";
import { useOffers } from "../../frame/search/offers.ts";
import { InTop } from "../../frame/top.tsx";
import { Rename } from "../rename.tsx";

/** As long as the name of a screen can be. */
const LONGEST = 60;

const rename =
  (title: string): Change<Screen> =>
  (doc) => ({ ...doc, title });

/** A template stays where it is, and new screens can start from it. */
const asTemplate =
  (is: boolean): Change<Screen> =>
  ({ template: _, ...doc }) =>
    is ? { ...doc, template: true } : doc;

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
  onPreview: () => void;
}

/** Where the user is, and a way to another screen or page. */
function Where({ id, file, screen, page, screens }: Omit<Props, "state" | "onGo" | "onTurn" | "onPreview">) {
  const { title, size, grid, pages } = screen;
  const [isNamed, setNamed] = useState(false);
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
      <At
        title={title}
        about={`${size.width} × ${size.height} · ${grid.columns} × ${grid.rows} cells`}
        items={items}
        takesFocus={isRenamed}
      />
      <Button kind="bare" icon="edit" tip="Rename the screen" onClick={() => setNamed(true)} />
    </>
  );
}

/** Edit's part of the top line. */
export function Line({ state, onGo, onTurn, onPreview, ...where }: Props) {
  const { file, screen, id, page } = where;
  const name = `mine/${id}`;
  const isTemplate = screen.template === true;
  const mark = () => {
    file.change(asTemplate(!isTemplate));
    say(
      isTemplate ? `“${screen.title}” is no template any more.` : `New screens can start from “${screen.title}” now.`,
    );
  };
  useOffers([
    ...(state.canUndo ? [{ title: "Undo", run: () => onTurn("undo") }] : []),
    ...(state.canRedo ? [{ title: "Redo", run: () => onTurn("redo") }] : []),
    { title: "Preview", run: onPreview },
  ]);
  return (
    <InTop>
      <Button kind="bare" className={styles.screens} onClick={() => go("screens")}>
        Screens
      </Button>
      <span className={styles.next}>
        <Icon name="right" />
      </span>
      <Where {...where} />
      <FileMenu
        exports={[
          { title: "Export this page…", what: { kind: "screen", name, page } },
          { title: "Export this screen…", what: { kind: "screen", name } },
        ]}
        items={[
          "line",
          {
            id: "template",
            title: isTemplate ? "No longer a template" : "Save as template",
            icon: "template",
            onChoose: mark,
          },
        ]}
      />
      <span className={styles.space} />
      {state.hasOld && <Old onTake={() => file.takeOld()} onDrop={() => file.dropOld()} what="screen" />}
      <Saved state={state} screen={state.checked ?? screen} name={name} onGo={onGo} />
      <Button
        kind="bare"
        icon="undo"
        tip={`Undo (${keysOf("undo")})`}
        disabled={!state.canUndo}
        onClick={() => onTurn("undo")}
      />
      <Button
        kind="bare"
        icon="redo"
        tip={`Redo (${keysOf("redo")})`}
        disabled={!state.canRedo}
        onClick={() => onTurn("redo")}
      />
      <Button icon="eye" onClick={onPreview}>
        Preview
      </Button>
    </InTop>
  );
}
