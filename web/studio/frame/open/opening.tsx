// What is dropped on the window, wherever that is, or chosen with File › Open a file. It says what it is, and what it may do, before anything is
// written.
import { useEffect, useMemo, useState } from "react";
import type { WireAddedFile, WireOffer } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { ask } from "../../server.ts";
import { say } from "../messages.tsx";
import { kindOf } from "./media.ts";
import { offerFile, type Said, useOffer, whyNot } from "./offer.ts";
import styles from "./package-question.module.css";
import { PackageQuestion } from "./package-question.tsx";
import { takeFocus, UseScreen } from "./use-screen.tsx";
import { UseWidget } from "./use-widget.tsx";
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
          <Note kind="alert">It can't be read. If it is a folder, open the files in it.</Note>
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
  const [done, setDone] = useState<WireOffer>();
  const { offer, said, busy, choose, install, cancel } = useOffer(undefined, setDone);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each file.
  useEffect(() => void choose(() => offerFile(file)), [file]);
  const close = () => {
    cancel();
    onClose();
  };
  const screens = done?.inside.screens ?? [];
  const alone = done && widgetAlone(done);
  const isAsking = offer && offer.ask !== "no" && !done;
  return (
    <Dialog
      help="files-and-backups/bring-in-a-file"
      title={done ? `${done.title} is installed` : "Open a file"}
      onClose={close}
      foot={
        isAsking ? undefined : (
          <Button ref={done ? takeFocus : undefined} onClick={close}>
            {done && screens.length > 0 ? "Not now" : "Close"}
          </Button>
        )
      }
    >
      {!done && <p className={styles.about}>{about}</p>}
      {busy && <Note kind="status">{busy}</Note>}
      {said && <Why said={said} />}
      {isAsking && (
        <PackageQuestion
          key={offer.offer}
          isBare
          offer={offer}
          busy={busy !== ""}
          onYes={(remove) => install(offer, true, remove)}
          onNo={close}
        />
      )}
      {done && alone && <UseWidget offer={done} {...alone} onDone={onClose} />}
      {done && !alone && screens.length === 0 && (
        <p>
          {done.inside.widgets.length > 0
            ? "Its widgets are among the others now, in Edit and under Widgets."
            : "You find it in the Marketplace, with all that is installed."}
        </p>
      )}
      {done &&
        screens.map(({ id }, at) => (
          <UseScreen key={id} name={`${done.id}/${id}`} isNext={at === 0} onDone={onClose} />
        ))}
    </Dialog>
  );
}

/** The widget that is all there is in a file somebody gave. */
function widgetAlone({ id, inside: { widgets, themes, screens, plugin } }: WireOffer) {
  const [own, ...more] = widgets;
  const isAlone = own && ![more, themes, screens].some(({ length }) => length > 0) && !plugin;
  return isAlone && id.startsWith("shared.") ? { name: `${id}/${own.id}`, title: own.title } : undefined;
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
        say(had ? `It was in your library already, as ${name}.` : `It is in your library, as ${name}.`);
        return onClose();
      }
      setSaid(await whyNot(answer));
    } catch {
      setSaid({ code: "gone", say: "The server doesn't answer.", problems: [], more: 0 });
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
