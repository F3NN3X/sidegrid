import { type FormEvent, useId, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { WireDisplays, WireError, WireLetIn } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { useIsOpen } from "../../files/on-its-way.ts";
import { useNetwork } from "../../frame/network.ts";
import { isTyped, useUnsaved } from "../../frame/unsaved.tsx";
import { NOT_THERE, send } from "../../server.ts";
import styles from "./let-in.module.css";

/** Where the plugin for the Stream Deck can be had. */
const THEMELY = "https://github.com/F3NN3X/themely-streamdeck/releases";
const NEW = "new display";
/** Also said by who already knows that it is one. */
export const REMOTE = "remote";
const EDITOR = "editor";
/** How each is let in, and what it is called. */
const WAYS = {
  [NEW]: { path: "/api/displays/pair", word: "The display", usual: "Kitchen tablet" },
  [REMOTE]: { path: "/api/remotes/pair", word: "The remote", usual: "Stream Deck" },
  [EDITOR]: { path: "/api/editors/pair", word: "The PC", usual: "Laptop" },
};
/** One that is there comes back. Its id can be the name of another way, as of a display that was called Remote. */
const AGAIN = "display:";
export const again = (id: string) => AGAIN + id;
const isWay = (kind: string): kind is keyof typeof WAYS => Object.hasOwn(WAYS, kind);
/** Each of these shows a code of six letters. The server makes nothing of whatever else is typed between them (displays/pairing.rs). */
const LETTERS = 6;
const lettersIn = (typed: string) => typed.replace(/[^a-z]/gi, "").toUpperCase();
/** These refusals are about the code, and not about what it is for. */
const OF_CODE = ["code", "wait"];
/** Where the page of a display is, on this PC. */
export const PAGE = `http://localhost:${location.port}/`;

/** What it means that a remote may read values. */
export const READS = {
  label: "Allow reading values",
  hint: "All but private ones, such as appointments, and if the remote is on another PC, they go over the network unencrypted.",
};

/** What any remote may do, without being asked again. */
export const REMOTES_MAY =
  "Remotes can change screens and brightness, switch or lock pages, control the island, reload displays and manage alerts. They receive screen, display, page and alert names, current assignments and pending alert and agent counts. Reading values requires separate permission.";

interface Props {
  displays: WireDisplays["displays"];
  /** The display that is to come back, as `again` says it, or REMOTE. Left out: a new display. */
  which?: string;
  /** What a new display can show. The first one is chosen already. Left out: it isn't asked. */
  screens?: readonly { value: string; title: string }[];
  /** Other devices may open the page too. */
  others: boolean;
  /** Other PCs may edit, so one can be let in for that. */
  editors?: boolean;
  onClose: () => void;
  /** It is in: what to say about it, and its id. Not `isOpen`: this was closed before that, and another one can be open. */
  onDone: (what: string, id: string, isOpen: boolean) => void;
}

/** Lets a display or a remote in by the code it shows. */
export function LetIn({ displays, which, screens = [], others, editors, onClose, onDone }: Props) {
  const [kind, setKind] = useState(which ?? NEW);
  const [screen, setScreen] = useState(screens[0]?.value);
  const [said, setSaid] = useState("");
  /** What is wrong with the code. */
  const [wrong, setWrong] = useState("");
  const [busy, setBusy] = useState(false);
  const isOpen = useIsOpen();
  const form = useId();
  const fields = useRef<HTMLFormElement>(null);
  const isIn = useUnsaved("let in", () => isTyped(fields.current));
  const isNew = isWay(kind);
  const way = WAYS[isWay(kind) ? kind : NEW];
  const { now: network } = useNetwork();
  const isEditor = kind === EDITOR;
  const open = network?.secure ? "What goes over the network is encrypted only at an https address." : undefined;
  const pc = network?.pc ? `http://${network.pc.toLowerCase()}:${network.port}/` : PAGE;

  const codeField = useRef<HTMLInputElement>(null);
  // What it is comes first, and is right already most of the time.
  useLayoutEffect(() => codeField.current?.focus(), []);
  /** Somebody typed after the code was sent. What they type stays theirs. */
  const isTypedSince = useRef(false);

  /** Says it at the code, which is ready to be typed again. Said twice, it comes twice, so that it is seen and read out again. */
  const refuse = (why: string) => {
    flushSync(() => setWrong(""));
    if (!isTypedSince.current) codeField.current?.select();
    setWrong(why);
  };
  const letIn = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    isTypedSince.current = false;
    setSaid("");
    const typed = new FormData(event.currentTarget);
    const title = String(typed.get("title") ?? "").trim();
    const code = lettersIn(String(typed.get("code")));
    if (code.length !== LETTERS) return refuse("Enter the six letters that the device shows.");
    const body = {
      code,
      ...(title && { title }),
      ...(!isNew && { display: kind.slice(AGAIN.length) }),
      ...(kind === NEW && screen && { screen }),
      ...(kind === REMOTE && { reads: typed.has("reads") }),
    };
    setBusy(true);
    setWrong("");
    try {
      const answer = await send("POST", way.path, body);
      if (answer.ok) {
        const { id } = (await answer.json()) as WireLetIn;
        isIn();
        return onDone(`Paired ${title || way.word}${isEditor ? " with editing access" : ""}.`, id, isOpen.current);
      }
      const { error } = (await answer.json()) as WireError;
      if (!OF_CODE.includes(error.code)) setSaid(error.say);
      // Another code is there by now, and this is about the one before.
      else if (lettersIn(codeField.current?.value ?? "") === code) refuse(error.say);
    } catch {
      setSaid(NOT_THERE);
    }
    setBusy(false);
  };

  return (
    <Dialog
      title={kind === REMOTE ? "Pair remote" : "Add a display"}
      help={kind === REMOTE ? "remotes" : isEditor ? "displays/edit-from-another-pc" : "displays/in-a-browser"}
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" type="submit" form={form} disabled={busy}>
            Pair
          </Button>
        </>
      }
    >
      {isEditor ? (
        <>
          <p className={styles.lead}>
            Open <code>{pc}studio</code> in the browser of the other PC. It shows a code of six letters.
          </p>
          <small className={styles.lead}>
            It can then change your screens, widgets, themes and library, until you revoke its access. Your settings,
            passwords, programs, packages and alerts are not told to it.{" "}
            {others
              ? (open ?? "Network traffic is unencrypted.")
              : "Turn on Let other devices connect in Settings › Network first."}
          </small>
        </>
      ) : kind === REMOTE ? (
        <>
          <p className={styles.lead}>
            The remote shows a code of six letters. On a Stream Deck, install the{" "}
            <a href={THEMELY} target="_blank" rel="noreferrer">
              Themely plugin
            </a>
            , add one of its keys and select <b>Get a code</b> in the settings of that key.
          </p>
          <small className={styles.lead}>
            {REMOTES_MAY} This one can do so until you unpair it. A Stream Deck is paired once, for all its keys.
          </small>
        </>
      ) : (
        <>
          <p className={styles.lead}>
            Open <code>{PAGE}</code> on this PC{others && ", or with its name instead of localhost on another device"}.
            The browser shows a six-letter code.
          </p>
          <small className={styles.lead}>
            {others
              ? `Until you pair it, another device sees only that code and the name of this PC. ${open ?? "What goes over the network isn't encrypted."}`
              : "Only this PC can open the page of a display."}{" "}
            After pairing, its address includes an access key. Keep it private.
          </small>
        </>
      )}
      <form
        ref={fields}
        id={form}
        className={styles.form}
        onSubmit={letIn}
        onInput={() => {
          isTypedSince.current = true;
        }}
        noValidate
      >
        <Field label="Device type">
          <Choice
            value={kind}
            onChange={(event) => setKind(event.target.value)}
            options={[
              { value: NEW, title: "A new display" },
              ...displays.map((display) => ({ value: again(display.id), title: `${display.title}, again` })),
              { value: REMOTE, title: "A remote, such as a Stream Deck" },
              ...(editors ? [{ value: EDITOR, title: "PC with editing access" }] : []),
            ]}
          />
        </Field>
        <Field label="Code" wrong={wrong}>
          <Text
            ref={codeField}
            name="code"
            className={styles.code}
            maxLength={20}
            required
            onChange={() => setWrong("")}
          />
        </Field>
        {isNew && (
          <Field label="Name">
            <Text name="title" maxLength={60} placeholder={way.usual} />
          </Field>
        )}
        {kind === NEW && screens.length > 0 && (
          <Field label="Screen to show">
            <Choice value={screen} options={[...screens]} onChange={({ target }) => setScreen(target.value)} />
          </Field>
        )}
        {kind === REMOTE && (
          <Field {...READS} across>
            <Switch name="reads" />
          </Field>
        )}
        {said && <Note kind="alert">{said}</Note>}
      </form>
    </Dialog>
  );
}
