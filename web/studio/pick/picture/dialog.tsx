import { type ReactNode, useEffect, useRef, useState } from "react";
import { valueIn } from "../../../engine/theme/pictures.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { isEditor, NO_ADDRESS } from "../../editor.ts";
import { MINE } from "../../files/names.ts";
import { useDrop } from "../../frame/drop.ts";
import { useUnsaved } from "../../frame/unsaved.tsx";
import { ValueButton } from "../value/button.tsx";
import { MineList } from "./library.tsx";
import { add, useMine } from "./mine.ts";
import styles from "./picture.module.css";
import { Programs } from "./programs.tsx";

type From = "library" | "pc" | "value" | "address" | "program";
/** What not every place for a picture takes. */
export type Takes = "video" | "value" | "program";

const FILES = { still: ".png,.jpg,.jpeg,.webp,.svg", moving: ",.mp4,.webm" };

const fromOf = (picture = ""): From =>
  picture.startsWith("http") ? "address" : valueIn(picture) ? "value" : "library";

interface Props {
  title: string;
  /** What is there now. */
  value: string | undefined;
  takes: readonly Takes[];
  /** A picture that is added is made as large as this. */
  size: { width: number; height: number };
  /** It was decided on. Undefined: it is there. Else why it can't be, in a sentence, and all is as it was. So it is after `stop` too. */
  onUse: (picture: string, stop: AbortSignal) => Promise<string | undefined>;
  onClose: () => void;
  /** How it would look with the one that is chosen now. */
  children?: (picture: string | undefined) => ReactNode;
}

/** The one place to choose a picture, wherever it comes from. Nothing is changed before somebody says so. */
export function PictureDialog({ title, value, takes, size, onUse, onClose, children }: Props) {
  const [from, setFrom] = useState<From>(() => fromOf(value));
  const [picture, choose] = useState(value);
  const before = value?.startsWith("http") ? value : "";
  const [typed, type] = useState(before);
  const isUsed = useUnsaved("picture", () => typed !== before);
  const [why, setWhy] = useState<string[]>([]);
  const [isBusy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const asking = useRef<AbortController>(undefined);
  // Closed, nobody is there to hear that it can't be.
  useEffect(() => () => asking.current?.abort(), []);
  const hasVideo = takes.includes("video");
  const { again, ...mine } = useMine(hasVideo);
  const pick = (next: string | undefined) => {
    setWhy([]);
    choose(next);
  };
  /** Undefined: it can be used here. Else why not. */
  const whyNotHere = (name: string) => {
    if (!hasVideo && /\.(mp4|webm)$/.test(name)) return "Video isn't supported here. Added to your library.";
    return name.endsWith(".woff2") ? "This is a font. Added to your library. Choose a picture instead." : undefined;
  };
  /** All of them go into the library, and the first that can be used here is chosen. */
  const bring = async (list: Iterable<File>) => {
    const files = [...list];
    if (files.length === 0) return;
    setWhy([]);
    setBusy(true);
    const names: string[] = [];
    const not: string[] = [];
    for (const file of files) {
      const done = await add(file, size);
      const wrong = typeof done === "string" ? done : whyNotHere(done.name);
      if (wrong) not.push(files.length > 1 ? `${file.name}: ${wrong}` : wrong);
      else if (typeof done !== "string") names.push(done.name);
    }
    if (names[0]) {
      choose(`${MINE}${names[0]}`);
      setFrom("library");
    }
    setWhy(not);
    await again();
    setBusy(false);
  };
  const isOver = useDrop(isBusy ? undefined : (files) => void bring(files));
  const use = async () => {
    if (!picture) return;
    setBusy(true);
    const stop = new AbortController();
    asking.current = stop;
    const refused = await onUse(picture, stop.signal);
    if (stop.signal.aborted) return;
    if (refused === undefined) {
      isUsed();
      return onClose();
    }
    setWhy([refused]);
    setBusy(false);
  };
  const sources: { value: From; title: string }[] = [
    { value: "library", title: "Library" },
    { value: "pc", title: "This PC" },
    ...(takes.includes("value") ? [{ value: "value" as const, title: "Your values" }] : []),
    ...(takes.includes("program") && !isEditor ? [{ value: "program" as const, title: "Programs" }] : []),
    { value: "address", title: "Address" },
  ];
  return (
    <Dialog
      help="backgrounds"
      title={title}
      isWide={children !== undefined}
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" disabled={!picture || isBusy} onClick={() => void use()}>
            {isBusy ? "One moment" : "Use it"}
          </Button>
        </>
      }
    >
      <div className={children ? styles.both : undefined} data-over={isOver || undefined}>
        <div className={styles.from}>
          <Segments label="Source" options={sources} value={from} onValue={setFrom} />
          {from === "library" && (
            <MineList
              {...mine}
              chosen={picture?.startsWith(MINE) ? picture.slice(MINE.length) : undefined}
              onChoose={(name) => pick(`${MINE}${name}`)}
            />
          )}
          {from === "pc" && (
            <div className={styles.drop}>
              <Icon name="upload" />
              <p>{`Drop a picture${hasVideo ? " or a video" : ""} here. It is added to your library at the size your display needs.`}</p>
              <Button disabled={isBusy} onClick={() => input.current?.click()}>
                Choose a file
              </Button>
              <input
                ref={input}
                hidden
                type="file"
                multiple
                aria-label="File to add"
                accept={FILES.still + (hasVideo ? FILES.moving : "")}
                onChange={({ target }) => {
                  void bring(target.files ?? []);
                  target.value = "";
                }}
              />
            </div>
          )}
          {from === "value" && (
            <Field label="Picture source" hint="Updates automatically, for example with album covers or game art.">
              <ValueButton
                chosen={valueIn(picture ?? "") ?? ""}
                only={["picture"]}
                onChoose={(name) => pick(name ? `{${name}}` : undefined)}
              />
            </Field>
          )}
          {from === "program" && <Programs onChoose={pick} />}
          {from === "address" && isEditor && (
            <Note>
              <p>{NO_ADDRESS}</p>
            </Note>
          )}
          {from === "address" && !isEditor && (
            <Field
              label="Picture URL"
              hint="It starts with https://. Sidegrid fetches it and keeps it, so displays never contact that site. It appears once it is used."
            >
              <Text
                type="url"
                placeholder="https://"
                maxLength={500}
                value={typed}
                onChange={({ target }) => {
                  type(target.value);
                  pick(/^https?:\/\/\S+$/.test(target.value.trim()) ? target.value.trim() : undefined);
                }}
              />
            </Field>
          )}
          {why.length > 0 && (
            <Note kind="alert">
              {why.map((words) => (
                <p key={words}>{words}</p>
              ))}
            </Note>
          )}
        </div>
        {children && <div className={styles.beside}>{children(picture)}</div>}
      </div>
    </Dialog>
  );
}
