// What is dropped on the window, wherever that is, or chosen with File › Open a file. It says what it is, and what it may do, before anything is
// written.
import { useEffect, useMemo, useState } from "react";
import type { WireAddedFile } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { ask } from "../../server.ts";
import { say } from "../messages.tsx";
import { InstallDialog } from "./install.tsx";
import { kindOf } from "./media.ts";
import { offerFile, type Said, whyNot } from "./offer.ts";
import styles from "./package-question.module.css";
import { Why } from "./why.tsx";

/** The most the server takes. Of one that is larger it only says so when all of it was sent. */
const LARGEST = 70 * 1024 * 1024;
const TOO_LARGE: Said = { code: "large", say: "It is larger than 70 MB.", problems: [], more: 0 };

interface Props {
  file: File;
  /** So many wait behind it. */
  more: number;
  onClose: () => void;
}

/** One file, until it is where it belongs or the user doesn't want it. */
export default function Opening({ file, more, onClose }: Props) {
  const [kind, setKind] = useState<Awaited<ReturnType<typeof kindOf>> | "unread">();
  useEffect(() => {
    kindOf(file)
      .then(setKind)
      .catch(() => setKind("unread"));
  }, [file]);
  const about = more > 0 ? `${file.name}, and ${more} more after it` : file.name;
  if (kind === undefined) return null;
  if (kind === "unread" || file.size > LARGEST)
    return (
      <Dialog
        help="files-and-backups/bring-in-a-file"
        title="Open a file"
        onClose={onClose}
        foot={<Button onClick={onClose}>Close</Button>}
      >
        <p className={styles.about}>{about}</p>
        {kind === "unread" ? (
          <Note kind="alert">Can't read this file. If you selected a folder, open the files inside it.</Note>
        ) : (
          <Why said={TOO_LARGE} />
        )}
      </Dialog>
    );
  const Which = kind.is === "package" ? OfPackage : OfLibrary;
  return <Which file={file} about={about} word={kind.word} onClose={onClose} />;
}

interface OneProps {
  file: File;
  about: string;
  word: string;
  onClose: () => void;
}

function OfPackage({ file, about, onClose }: OneProps) {
  return (
    <InstallDialog
      help="files-and-backups/bring-in-a-file"
      title="Open a file"
      about={about}
      of={file}
      get={() => offerFile(file)}
      onClose={onClose}
    />
  );
}

const inWords = (bytes: number) =>
  bytes < 1024 * 1024 ? `${Math.max(1, Math.round(bytes / 1024))} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

function OfLibrary({ file, about, word, onClose }: OneProps) {
  const [isBusy, setBusy] = useState(false);
  const [said, setSaid] = useState<Said>();
  const isPicture = word === "a picture";
  const picture = useMemo(() => (isPicture ? URL.createObjectURL(file) : undefined), [file, isPicture]);
  useEffect(() => () => void (picture && URL.revokeObjectURL(picture)), [picture]);
  const add = async () => {
    setBusy(true);
    setSaid(undefined);
    try {
      const answer = await ask(`/api/library?${new URLSearchParams({ name: file.name })}`, {
        method: "POST",
        body: file,
      });
      if (answer.ok) {
        const { name, had } = (await answer.json()) as WireAddedFile;
        say(had ? `Already in your library as ${name}.` : `Added to your library as ${name}.`);
        return onClose();
      }
      setSaid(await whyNot(answer));
    } catch {
      setSaid({ code: "gone", say: "Server not responding. Check that Sidegrid is running.", problems: [], more: 0 });
    }
    setBusy(false);
  };
  // Nobody knows what it is: the server says why it can't be used, and keeps nothing of it.
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each file.
  useEffect(() => void (word === "" && add()), [file]);
  return (
    <Dialog
      help="files-and-backups/bring-in-a-file"
      title="Open a file"
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>{word ? "Cancel" : "Close"}</Button>
          {word && (
            <Button kind="main" disabled={isBusy} onClick={add}>
              Add to the library
            </Button>
          )}
        </>
      }
    >
      <p className={styles.about}>{about}</p>
      {picture && <img className={styles.picture} src={picture} alt="" />}
      {word && <p>{`This is ${word} of ${inWords(file.size)}. In your library any screen can use it.`}</p>}
      {said && <Why said={said} />}
    </Dialog>
  );
}
