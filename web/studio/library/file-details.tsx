import { Button, Buttons } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Note } from "../../ui/note.tsx";
import { Uses } from "../draw/uses.tsx";
import { Facts } from "../pick/font/facts.tsx";
import { idOf } from "../pick/font/mine.ts";
import styles from "./file-details.module.css";
import type { File } from "./files.ts";
import { Player, Preview } from "./picture.tsx";
import { Tags } from "./tags.tsx";
import { count, kindOf, sizeOf } from "./words.ts";

const day = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });

interface Props {
  files: File[];
  /** Those that are the same as the one that is shown. */
  same: File[];
  isBusy: boolean;
  onChoose: (names: string[]) => void;
  onDelete: () => void;
}

/** What is chosen: one file with all there is to say of it, or how many there are and what can be done with all of them. */
export function FileDetails({ files, same, isBusy, onChoose, onDelete }: Props) {
  const [file] = files;
  if (!file) return null;
  const names = files.map(({ name }) => name);
  const bytes = files.reduce((sum, one) => sum + one.bytes, 0);
  const used = files.filter(({ uses }) => uses.length > 0).length;
  const isOne = files.length === 1;
  const canGo = files.some(({ version }) => version);
  const remove = (
    <Buttons>
      <Button kind="bad" icon="trash" disabled={isBusy || !canGo} onClick={onDelete}>
        {isOne ? "Delete" : `Delete ${files.length} files`}
      </Button>
    </Buttons>
  );
  if (!isOne)
    return (
      <Details title={`${files.length} files`} about={sizeOf(bytes)} onClose={() => onChoose([])}>
        <Group>
          <p>{used === 0 ? "Nothing uses them." : `${used} of them ${used === 1 ? "is" : "are"} used.`}</p>
          {remove}
        </Group>
        <Group title="Tags">
          <Tags names={names} />
        </Group>
      </Details>
    );
  return (
    <Details title={file.name} about={kindOf(file)} onClose={() => onChoose([])}>
      <Group>
        <div className={styles.large}>
          {file.kind === "video" && !file.problem ? <Player key={file.version} file={file} /> : <Preview file={file} />}
        </div>
        {file.problem && <Note kind="alert">{file.problem}</Note>}
        <p className={styles.facts}>
          {sizeOf(file.bytes)}
          {file.changed && `, since ${day.format(new Date(file.changed))}`}
        </p>
        {remove}
      </Group>
      {file.font && !file.problem && (
        <Group>
          <Facts font={{ id: idOf(file.name), title: file.font.family || file.name, about: file.font }} />
        </Group>
      )}
      <Group title={file.uses.length > 0 ? "Used in" : undefined}>
        {file.uses.length > 0 ? <Uses uses={file.uses} open /> : <p className={styles.facts}>Nothing uses it.</p>}
      </Group>
      {same.length > 0 && (
        <Group title="The same file">
          <p className={styles.facts}>{count(same.length, "other file")} with the very same content.</p>
          <Buttons>
            {same.map(({ name }) => (
              <Button key={name} onClick={() => onChoose([name])}>
                {name}
              </Button>
            ))}
          </Buttons>
        </Group>
      )}
      {file.version && (
        <Group title="Tags">
          <Tags key={file.name} names={names} />
        </Group>
      )}
    </Details>
  );
}
