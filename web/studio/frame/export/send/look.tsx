// The third step: what others get, and what happens then. The sentence over the button is always there, and says only what is certain.
import { useMemo } from "react";
import type { Card, Screen, WireMarketTry, WireSendChoice, WireSendLook } from "../../../../formats/types.ts";
import { Note } from "../../../../ui/note.tsx";
import { Tick } from "../../../../ui/switch.tsx";
import { useAround } from "../../../draw/around.ts";
import { oneCard } from "../../../draw/one.ts";
import { Picture } from "../../../draw/picture.tsx";
import { asTried } from "../../../marketplace/try/shown.ts";
import { mockUp, readBy } from "../../../pick/theme/mock-up.ts";
import { sizeOf } from "../../../pick/widget/shelf.tsx";
import { MayList } from "../../open/package-question.tsx";
import { inWords } from "../../save-as.ts";
import { Choices, type Chosen } from "./choices.tsx";
import styles from "./send.module.css";

const NO_CHOICES: readonly WireSendChoice[] = [];
const WORN = { theme: "sidegrid/classic" };

/** The screen with its pictures from where they are here: those in the file are the same, and only a screen that is saved can show them. */
function withPictures(doc: object, choices: readonly WireSendChoice[]): Screen {
  const here = new Map(choices.flatMap(({ file, id }) => (file ? [[file, id.replace(/^picture /, "")] as const] : [])));
  return JSON.parse(JSON.stringify(doc), (_, value) => here.get(value) ?? value);
}

/** How it looks in the file that is sent, with made-up values, so nothing of the user's is seen in a picture of it. */
function Drawn({ drawn, choices = NO_CHOICES }: { drawn: WireMarketTry; choices?: readonly WireSendChoice[] }) {
  const known = useAround()?.known;
  const tried = useMemo(() => {
    const at = `/api/market-try/${drawn.key}`;
    return { ...asTried(drawn, at), at };
  }, [drawn]);
  const [theme, widget] = [drawn.themes[0]?.name, drawn.widgets[0]?.name];
  const whole = drawn.screens?.[0]?.doc;
  const screen = useMemo(() => {
    if (whole) return withPictures(whole, choices);
    if (widget === undefined) return theme === undefined ? undefined : mockUp(theme);
    const { width, height } = sizeOf(tried, widget);
    const card: Card = { id: "one", widget, at: [0, 0, 1, 1] };
    return oneCard(WORN, card, width, height);
  }, [theme, widget, tried, whole, choices]);
  const read = useMemo(() => (known && widget === undefined && !whole ? readBy(known) : known), [known, widget, whole]);
  return screen && read && <Picture className={styles.drawn} name="mine/sent" {...{ screen, tried }} known={read} />;
}

/** Why a person at Themely may look at it first. That one does is never certain: a trusted author's version can go live by itself. */
const WHY = {
  pulled: "A person may look at it first, because the earlier versions were withdrawn. ",
  more: "A person may look at it first, because it may do more. ",
  reworded: "A person may look at it first, because what it may do is described differently now. ",
  other: "A person may look at it first. ",
};

/** What comes after the checks. */
function Outcome({ look: { goes, because } }: { look: WireSendLook }) {
  if (because === "first" || because === "unpublished")
    return (
      <p>
        Themely may accept this by itself as soon as its checks pass, or a person looks at it first.{" "}
        {because === "first"
          ? "Nobody gets it before you publish its page on Themely."
          : "Nobody new gets it before you publish its page on Themely. Those who already have the package can download it there."}{" "}
        Once the page is public, everyone can get it, and you can't take it back from here.
      </p>
    );
  const all =
    "Everyone who has it gets it as an update, also those who update automatically. You can't take it back from here.";
  if (goes === "itself") return <p>{`This goes live by itself as soon as Themely's checks pass. ${all}`}</p>;
  return <p>{`This may go live by itself as soon as Themely's checks pass. ${because ? WHY[because] : ""}${all}`}</p>;
}

/** What the button for it says: without a public page nobody new gets it yet. */
export const sendsAs = ({ because }: WireSendLook) =>
  because === "first" || because === "unpublished" ? "Send" : "Send and publish";

const NONE = { first: "Nobody has a version of it yet.", pulled: "The earlier versions were withdrawn." };

function List({ title, lines }: { title: string; lines: WireSendLook["inside"] }) {
  if (lines.length === 0) return null;
  return (
    <section className={styles.list} aria-label={title}>
      <h3>{title}</h3>
      <MayList may={lines} />
    </section>
  );
}

interface Props {
  look: WireSendLook;
  isMine: boolean;
  onMine: (isMine: boolean) => void;
  chosen: Chosen;
  /** Something was ticked since, so this isn't what would be sent. */
  isOld: boolean;
  onChoose: (chosen: Chosen) => void;
}

export function Look({ look, isMine, onMine, chosen, isOld, onChoose }: Props) {
  const { id, title, author, before, version, bytes, inside, left, own, files, may, more, waits } = look;
  const { code, findings, stops, others, costs, drawn, choices = NO_CHOICES, texts = [] } = look;
  return (
    <>
      <p>
        <b>{title}</b> by {author}
        <br />
        {`${id} ${version}, ${inWords(bytes)}. `}
        {before ? `The next version after ${before}.` : NONE[look.because === "pulled" ? "pulled" : "first"]}
      </p>
      {own.length > 0 && (
        <Note kind="alert">
          <p>This looks like yours, and everybody would see it. Go back and change it, or send it if it may be seen.</p>
          <MayList may={own} />
        </Note>
      )}
      {drawn && <Drawn {...{ drawn, choices }} />}
      {choices.length > 0 && <Choices {...{ choices, chosen, onChoose }} />}
      {texts.length > 0 && (
        <section className={styles.list} aria-label="Your texts">
          <h3>Your texts</h3>
          <p className={styles.dim}>
            Read all of them. Sidegrid can't know that a name, a room or a number is private. To change one, change it
            where you typed it.
          </p>
          <div className={styles.texts}>
            <MayList may={texts} />
          </div>
        </section>
      )}
      <List title="In the file" lines={inside} />
      <List title="Left out" lines={left} />
      {files && (
        <section className={styles.list} aria-label="Files">
          <h3>Files</h3>
          <p>Sent as it is. Sidegrid removes nothing.</p>
          <ul className={styles.files}>
            {files.map((file) => (
              <li key={file}>{file}</li>
            ))}
          </ul>
        </section>
      )}
      <List title="What it may do" lines={may.length > 0 ? may : [{ say: "Nothing that has to be asked about." }]} />
      <List title="What the version before may not do" lines={more} />
      {findings.length > 0 && (
        <Note kind={stops ? "alert" : "info"}>
          <p>
            {stops
              ? "Themely takes no theme with a warning. Mend these first, and look again."
              : "The checker found something. You can send it all the same."}
          </p>
          <ul className={styles.findings}>
            {findings.map(({ at, problem, fix }) => (
              <li key={`${at} ${problem}`}>
                {fix ? `${problem}: ${fix}` : problem}
                {at && <small>{at}</small>}
              </li>
            ))}
          </ul>
        </Note>
      )}
      {costs.length > 0 && <p>{`Whoever uses this needs ${costs.join(" and ")}, which costs money.`}</p>}
      {code && (
        <Note>
          <p>
            It has code in it, which runs on the PC of everybody who installs it. Send it only if you know what that
            code does.
          </p>
        </Note>
      )}
      <Note>
        <p>
          {files
            ? "Everybody can see what you send. Sidegrid looked for addresses, keys, places of files and names of yours in its texts, and can't recognise them all. It doesn't look into pictures and other files that aren't text. Look through the folder yourself."
            : "Everybody can see what you send. Sidegrid leaves out the addresses, keys, places of files and names of yours that it recognises, and it can't recognise them all. Read its titles and texts, and look at its pictures."}
        </p>
      </Note>
      <section className={styles.outcome} aria-label="What happens then">
        {isOld && <p>You changed what goes along. Look again before you send it.</p>}
        {!isOld && waits && (
          <p>
            It doesn't work without something that isn't ticked. Tick what may go, and look again. Until then the
            picture shows it with all of that, and it can't be sent.
          </p>
        )}
        {!isOld && !waits && others && (
          <Tick checked={isMine} onChange={({ target }) => onMine(target.checked)}>
            I made the pictures, videos and fonts in it, or I may share them and have named who made them.
          </Tick>
        )}
        {!isOld && !waits && <Outcome look={look} />}
      </section>
    </>
  );
}
