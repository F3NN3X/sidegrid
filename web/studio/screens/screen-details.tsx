import type { Screen } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { MenuButton, type MenuItem } from "../../ui/menu.tsx";
import { Note } from "../../ui/note.tsx";
import { Segments } from "../../ui/segments.tsx";
import { Small } from "../draw/small.tsx";
import type { Change } from "../files/document.ts";
import { useFile } from "../files/use.ts";
import { Name } from "../form/name.tsx";
import { go } from "../frame/address.ts";
import { sizeOf } from "./screen-card.tsx";
import styles from "./screen-details.module.css";
import { MINE } from "./server.ts";

const put =
  (more: Partial<Screen>): Change<Screen> =>
  (doc) => ({ ...doc, ...more });

const FIT = [
  { value: "fill", title: "Stretch" },
  { value: "keep", title: "Fit" },
] as const;

interface Props {
  id: string;
  /** The names of the displays that show it now. */
  shownOn: string[];
  /** Where it can be shown. */
  displays: MenuItem[];
  onSize: () => void;
  onCopy: () => void;
  onDelete: () => void;
  onClose: () => void;
}

/** A screen as a whole. What is on its pages is changed in Edit. */
export function ScreenDetails({ id, shownOn, displays, onSize, onCopy, onDelete, onClose }: Props) {
  const { doc, is, why, file } = useFile("screens", id);
  if (!doc)
    return <Details title={id} about={why ?? (is === "reading" ? "One moment" : "Unavailable")} onClose={onClose} />;
  return (
    <Details title={doc.title} about={sizeOf(doc)} onClose={onClose}>
      <Group>
        {is === "refused" && <Note kind="alert">Not on the displays yet. {why}</Note>}
        <Name title={doc.title} onName={(title) => file.change(put({ title }), { as: "title", isTyped: true })} />
        <Buttons>
          <Button kind="main" icon="edit" onClick={() => go("edit", id)}>
            Edit
          </Button>
          <MenuButton icon="monitor" label="Show on" items={displays} disabled={displays.length === 0}>
            Show on
          </MenuButton>
          <Button icon="copy" tip="Duplicate" onClick={onCopy} />
          <Button icon="trash" tip="Delete" onClick={onDelete} />
        </Buttons>
        <p className={styles.on}>{shownOn.length > 0 ? `On ${shownOn.join(", ")} now.` : "Not on a display now."}</p>
      </Group>
      <Group title="Size">
        <p className={styles.on}>{`${doc.size.width} × ${doc.size.height}`}</p>
        <Buttons>
          <Button onClick={onSize}>Resize…</Button>
        </Buttons>
      </Group>
      <Group title="On displays with a different aspect ratio">
        <Segments
          label="On displays with a different aspect ratio"
          options={FIT}
          value={doc.fit ?? "fill"}
          onValue={(fit) => file.change(put({ fit: fit === "fill" ? undefined : fit }))}
        />
        <p className={styles.on}>
          {doc.fit === "keep" ? "Keeps proportions. May leave blank edges." : "Stretches cells to fill the display."}
        </p>
      </Group>
      <Group title="Pages">
        <div className={styles.pages}>
          {doc.pages.map((page) => (
            <button
              key={page.id}
              type="button"
              className={styles.page}
              aria-label={`Edit ${page.title}`}
              onClick={() => go("edit", id, page.id)}
            >
              <Small name={`${MINE}${id}`} screen={doc} page={page.id} />
              <span>{page.title}</span>
            </button>
          ))}
        </div>
      </Group>
    </Details>
  );
}
