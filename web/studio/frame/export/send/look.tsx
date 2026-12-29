// The third step: what others get, and what happens then. The sentence over the button is always there, and says only what is certain.
import { useMemo } from "react";
import type { Card, WireSendLook } from "../../../../formats/types.ts";
import { Note } from "../../../../ui/note.tsx";
import { Tick } from "../../../../ui/switch.tsx";
import { type Around, useAround } from "../../../draw/around.ts";
import { oneCard } from "../../../draw/one.ts";
import { Picture } from "../../../draw/picture.tsx";
import { mockUp, readBy } from "../../../pick/theme/mock-up.ts";
import { sizeOf } from "../../../pick/widget/shelf.tsx";
import { MayList } from "../../open/package-question.tsx";
import { inWords } from "../../save-as.ts";
import styles from "./send.module.css";
import type { Thing } from "./thing.ts";

const WORN = { theme: "sidegrid/classic" };

/** How it looks with made-up values, so nothing of the user's is seen in a picture of it. */
function Drawn({ thing, around }: { thing: Thing; around: Around }) {
  const { name, kind } = thing;
  const { widgets, known } = around;
  const screen = useMemo(() => {
    if (kind === "theme") return mockUp(name);
    const { width, height } = sizeOf({ widgets }, name);
    const card: Card = { id: "one", widget: name, at: [0, 0, 1, 1] };
    return oneCard(WORN, card, width, height);
  }, [kind, name, widgets]);
  const read = useMemo(() => (kind === "theme" ? readBy(known) : known), [kind, known]);
  return <Picture className={styles.drawn} name={name} screen={screen} known={read} />;
}

/** What comes after the checks. */
function Outcome({ look }: { look: WireSendLook }) {
  const all =
    "Everyone who has it gets it as an update, also those who update automatically. You can't take it back from here.";
  if (look.goes === "itself") return <p>{`This goes live by itself as soon as Themely's checks pass. ${all}`}</p>;
  if (look.goes === "unknown") return <p>{`This may go live by itself as soon as Themely's checks pass. ${all}`}</p>;
  const first = "A person at Themely looks at this version first";
  if (look.because === "more")
    return (
      <>
        <p>{`${first}, because it may do more:`}</p>
        <MayList may={look.more} />
      </>
    );
  if (look.because === "first") return <p>{`${first}, because it is the first one.`}</p>;
  if (look.because === "unpublished") return <p>{`${first}, because its page on Themely isn't published yet.`}</p>;
  return <p>{`${first}.`}</p>;
}

/** What the button for it says. */
export const sendsAs = ({ goes }: WireSendLook) => (goes === "person" ? "Send" : "Send and publish");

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
  thing: Thing;
  look: WireSendLook;
  isMine: boolean;
  onMine: (isMine: boolean) => void;
}

export function Look({ thing, look, isMine, onMine }: Props) {
  const around = useAround();
  const { id, version, bytes, inside, left, may, findings, stops, others, costs } = look;
  return (
    <>
      <p>
        <b>{id}</b> {version}, {inWords(bytes)}
      </p>
      {thing.kind !== "package" && around && <Drawn thing={thing} around={around} />}
      <List title="In the file" lines={inside} />
      <List title="Left out" lines={left} />
      <List title="What it may do" lines={may.length > 0 ? may : [{ say: "Nothing that has to be asked about." }]} />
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
      <Note>
        <p>
          Everybody can see what you send. Sidegrid leaves out the addresses, keys, places of files and names of yours
          that it recognises, and it can't recognise them all. Read its titles and texts, and look at its pictures.
        </p>
      </Note>
      <section className={styles.outcome} aria-label="What happens then">
        {others && (
          <Tick checked={isMine} onChange={({ target }) => onMine(target.checked)}>
            I made the pictures, videos and fonts in it, or I may share them and have named who made them.
          </Tick>
        )}
        <Outcome look={look} />
      </section>
    </>
  );
}
