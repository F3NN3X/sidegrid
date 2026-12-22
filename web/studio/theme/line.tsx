import type { Screen, ThemeChanges } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Icon } from "../../ui/icon.tsx";
import type { MenuItem } from "../../ui/menu.tsx";
import styles from "../draw/line.module.css";
import type { OwnScreen } from "../draw/own.ts";
import { Saved } from "../draw/saved.tsx";
import { At, Old } from "../draw/where.tsx";
import type { Doc, State } from "../files/document.ts";
import { go } from "../frame/address.ts";
import { FileMenu } from "../frame/export/file-menu.tsx";
import { keysOf } from "../frame/keys/list.ts";
import { useOffers } from "../frame/search/offers.ts";
import { InTop } from "../frame/top.tsx";

type Opened<T extends object> = State<T> & { file: Doc<T> };

interface Props {
  id: string;
  screen: Screen;
  page: string;
  screens: OwnScreen[];
  /** The files that are changed here: the screen, and the changes to its theme. */
  own: Opened<Screen>;
  changes: Opened<ThemeChanges>;
  /** The theme that is seen. */
  theme: string;
  can: Record<"undo" | "redo", boolean>;
  onTurn: (to: "undo" | "redo") => void;
  /** Left out: it isn't the user's. */
  onDelete?: () => void;
}

/** Theme's part of the top line. */
export function Line({ id, screen, page, screens, own, changes, theme, can, onTurn, onDelete }: Props) {
  const items: MenuItem[] = [
    ...screens.map((one) => ({
      id: `screen ${one.id}`,
      title: one.title,
      on: one.id === id,
      onChoose: () => one.id !== id && go("theme", one.id),
    })),
    "line",
    ...screen.pages.map((one) => ({
      id: `page ${one.id}`,
      title: one.title,
      on: one.id === page,
      onChoose: () => go("theme", id, one.id),
    })),
  ];
  // Nothing was changed in most themes, and then there is no file to say something of.
  const isScreen = own.is !== "saved" || !["saving", "late", "refused", "waiting", "gone"].includes(changes.is);
  const olds = [
    { file: own, what: "screen" },
    { file: changes, what: "theme" },
  ].filter(({ file }) => file.hasOld);
  useOffers([
    ...(can.undo ? [{ title: "Undo", run: () => onTurn("undo") }] : []),
    ...(can.redo ? [{ title: "Redo", run: () => onTurn("redo") }] : []),
  ]);
  return (
    <InTop>
      <Button kind="bare" className={styles.screens} onClick={() => go("edit", id, page)}>
        Edit
      </Button>
      <span className={styles.next}>
        <Icon name="right" />
      </span>
      <At title={screen.title} about={screen.pages.find((one) => one.id === page)?.title ?? ""} items={items} />
      <FileMenu
        exports={[{ title: "Export this theme…", what: { kind: "theme", name: theme } }]}
        items={
          onDelete && [
            "line",
            { id: "delete", title: "Delete this theme…", icon: "trash", bad: true, onChoose: onDelete },
          ]
        }
      />
      <span className={styles.space} />
      {olds.map(({ file: { file }, what }) => (
        <Old key={what} what={what} onTake={() => file.takeOld()} onDrop={() => file.dropOld()} />
      ))}
      <Saved
        state={isScreen ? own : changes}
        screen={isScreen ? (own.checked ?? screen) : undefined}
        name={`mine/${id}`}
        onGo={(to) => go("theme", id, to)}
      />
      <Button
        kind="bare"
        icon="undo"
        tip={`Undo (${keysOf("undo")})`}
        disabled={!can.undo}
        onClick={() => onTurn("undo")}
      />
      <Button
        kind="bare"
        icon="redo"
        tip={`Redo (${keysOf("redo")})`}
        disabled={!can.redo}
        onClick={() => onTurn("redo")}
      />
    </InTop>
  );
}
