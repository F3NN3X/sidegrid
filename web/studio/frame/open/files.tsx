import { lazy, type ReactNode, Suspense } from "react";
import { Icon } from "../../../ui/icon.tsx";
import { useDrop } from "../drop.ts";
import { held } from "../held.ts";
import styles from "./files.module.css";

const Opening = lazy(() => import("./opening.tsx"));

const waiting = held<readonly { id: number; file: File }[]>([]);
let ids = 0;

/** Opens them one after the other: each says what it is first. */
export const openFiles = (files: Iterable<File>) =>
  waiting.set([...waiting.get(), ...[...files].map((file) => ({ id: ++ids, file }))]);

/** Has the user choose a file, as if it was dropped. */
export function chooseFile() {
  const input = document.createElement("input");
  input.type = "file";
  input.multiple = true;
  input.onchange = () => openFiles(input.files ?? []);
  input.click();
}

/** Says over the whole window that what is held over it can be dropped. */
export const DropHere = ({ title, children }: { title: string; children: ReactNode }) => (
  <div className={styles.drop}>
    <div>
      <Icon name="upload" />
      <b>{title}</b>
      <span>{children}</span>
    </div>
  </div>
);

/** What opens files, for the whole window. */
export function Files() {
  const [first, ...rest] = waiting.use();
  const isOver = useDrop(openFiles, true);
  return (
    <>
      {isOver && (
        <DropHere title="Drop to open">
          A .sidegrid file, a screen, a theme or a widget of Sidegrid, or a picture, a video or a font for your library.
        </DropHere>
      )}
      {first && (
        <Suspense>
          <Opening
            key={first.id}
            file={first.file}
            more={rest.length}
            onClose={() => waiting.set(waiting.get().filter((one) => one !== first))}
          />
        </Suspense>
      )}
    </>
  );
}
