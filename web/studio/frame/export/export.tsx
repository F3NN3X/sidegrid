// A page, a screen, a theme or a widget of the user's own as one file, for somebody else. What is in it and what isn't is seen before it is saved.
import { useEffect, useId, useRef, useState } from "react";
import type { Alerts, WireExport, WireMakeExport, WireMay } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { files, useFile } from "../../files/use.ts";
import { ask, send } from "../../server.ts";
import { say } from "../messages.tsx";
import { type Said, whyNot } from "../open/offer.ts";
import { Why } from "../open/why.tsx";
import { inWords, saveAs } from "../save-as.ts";
import { useUnsaved } from "../unsaved.tsx";
import styles from "./export.module.css";

export type What = Pick<WireMakeExport, "kind" | "name" | "page">;

/** As long as a name can be. */
const LONGEST = 60;
const GONE = "The server doesn't answer. Try again.";
const UNSAVED = "Your last changes aren't saved yet, so they wouldn't be in it. See what the top line says of them.";

/** What it says of itself, but for what it is called: the user has just written that. */
const saysOf = ({ title, inside, left }: WireExport) =>
  JSON.stringify([inside.map(({ say, more }) => [say.replace(`“${title}”`, "“”"), more]), left]);

const NO_ALERTS: Alerts = { format: 1, alerts: [] };
type With = NonNullable<WireMakeExport["alerts"]> | "none";

const said = (say: string): Said => ({ code: "", say, problems: [], more: 0 });

function List({ title, lines }: { title: string; lines: WireMay[] }) {
  return (
    <section className={styles.list} aria-label={title}>
      <h3>{title}</h3>
      <ul>
        {lines.map(({ say, more }) => (
          <li key={`${say} ${more}`}>
            {say}
            {more && <small>{more}</small>}
          </li>
        ))}
      </ul>
    </section>
  );
}

export default function Export({ what, onClose }: { what: What; onClose: () => void }) {
  const [made, setMade] = useState<WireExport>();
  const [title, setTitle] = useState<string>();
  const [author, setAuthor] = useState("");
  const [why, setWhy] = useState<Said>();
  const [isBusy, setBusy] = useState(true);
  const [alerts, setAlerts] = useState<With>("none");
  const { doc: { alerts: mine } = NO_ALERTS } = useFile("alerts", undefined, NO_ALERTS);
  /** What the one that is made was called, and by whom. */
  const as = useRef("");
  const form = useId();
  /** What it is called where it comes from. */
  const first = useRef<string>(undefined);
  const isSaved = useUnsaved("export", () => author !== "" || title !== first.current);
  const asked = JSON.stringify([title?.trim(), author.trim(), alerts]);

  /** Has the server make it. Undefined: it didn't, and that is said. */
  const make = async (): Promise<WireExport | undefined> => {
    if (!(await files.flush())) return void setWhy(said(UNSAVED));
    const more = { title: title?.trim() || undefined, author: author.trim() || undefined };
    const answer = await send("POST", "/api/export", {
      ...what,
      ...more,
      alerts: alerts === "none" ? undefined : alerts,
    });
    if (!answer.ok) return void setWhy(await whyNot(answer));
    const now = (await answer.json()) as WireExport;
    as.current = JSON.stringify([title?.trim() ?? now.title, author.trim(), alerts]);
    first.current ??= now.title;
    setTitle((typed) => typed ?? now.title);
    setMade(now);
    return now;
  };
  const during = async (doing: () => Promise<unknown>) => {
    setBusy(true);
    setWhy(undefined);
    await doing().catch(() => setWhy(said(GONE)));
    setBusy(false);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: when it opens, and with other alerts: what is in it is seen before it is saved.
  useEffect(() => void during(make), [alerts]);

  const save = async () => {
    const now = made && asked === as.current ? made : await make();
    if (!now) return;
    // Only what was seen is saved.
    if (made && saysOf(made) !== saysOf(now))
      return setWhy(said("Something in it was changed meanwhile. Look at it again, and then save it."));
    const answer = await ask(`/api/export/${now.export}`);
    if (!answer.ok) {
      as.current = "";
      return setWhy(await whyNot(answer));
    }
    saveAs(now.file, await answer.blob());
    say(`${now.file} is saved, with your downloads.`);
    isSaved();
    onClose();
  };
  const word = what.kind !== "screen" ? what.kind : what.page ? "page" : "screen";
  return (
    <Dialog
      help="files-and-backups/give-something-away"
      title={`Export this ${word}`}
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" type="submit" form={form} disabled={isBusy || !made}>
            Save the file
          </Button>
        </>
      }
    >
      <form
        id={form}
        className={styles.form}
        onSubmit={(event) => {
          event.preventDefault();
          void during(save);
        }}
      >
        <p className={styles.about}>
          {word === "theme"
            ? "One file with the theme as you see it, and the pictures and fonts it uses."
            : word === "widget"
              ? "One file with the widget and its script, when it has one. Whoever opens it in Sidegrid has it among their own."
              : "One file with all it needs of yours. Whoever opens it in Sidegrid gets a copy, and connects it themselves."}
        </p>
        {made && (
          <>
            <Field label="Name">
              <Text value={title ?? ""} maxLength={LONGEST} onChange={(event) => setTitle(event.target.value)} />
            </Field>
            <Field
              label="Made by"
              hint="Everybody who gets the file can read this. Left empty, it says somebody made it."
            >
              <Text value={author} maxLength={LONGEST} onChange={(event) => setAuthor(event.target.value)} />
            </Field>
            {what.kind === "screen" && mine.length > 0 && (
              <Field
                label="With its alerts"
                hint={`Of this ${word} are those that name it, or a page or a card in it. The programs whose notifications one shows never go along.`}
              >
                <Segments
                  options={[
                    { value: "none", title: "None", off: isBusy },
                    { value: "own", title: `Of this ${word}`, off: isBusy },
                    { value: "all", title: "All", off: isBusy },
                  ]}
                  value={alerts}
                  onValue={setAlerts}
                />
              </Field>
            )}
            <List title={`In the file (${inWords(made.bytes)})`} lines={made.inside} />
            {made.left.length > 0 && <List title="Left out" lines={made.left} />}
            <Note>
              <p>
                Sidegrid leaves out the addresses, keys, places of files and names of yours that it recognises. It can't
                recognise them all: not people or places it doesn't know, short keys, or addresses written in part or in
                pieces. Before you give the file away, check the name above, your titles and texts, and what your
                pictures show. If a widget or a theme has a script, read all of it.
              </p>
            </Note>
          </>
        )}
        {isBusy && !made && <p>One moment</p>}
        {why && <Why said={why} />}
      </form>
    </Dialog>
  );
}
