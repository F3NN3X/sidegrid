import { useRef, useState } from "react";
import type { WireMay, WireOffer, WireOfferNeeded } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { useFocusTaken } from "../focus.ts";
import { Hold } from "./hold.tsx";
import { Inside } from "./inside.tsx";
import styles from "./package-question.module.css";

/** What a package may do. What a command sends stands small under it. */
export function MayList({ may }: { may: WireMay[] }) {
  return (
    <ul className={styles.may}>
      {may.map(({ say, more }) => (
        <li key={`${say} ${more}`}>
          {say}
          {more && <small>{more}</small>}
        </li>
      ))}
    </ul>
  );
}

interface Props {
  /** It is in a dialog already, and needs no box of its own. */
  isBare?: boolean;
  offer: WireOffer;
  /** The version that was tried before this. */
  tried?: string;
  /** It is being installed. */
  busy: boolean;
  /** `remove`: what an earlier package of its name kept goes. Left out when there is nothing. */
  onYes: (remove?: boolean) => void;
  onNo: () => void;
}

/** What the user is asked before a package is installed. */
export function PackageQuestion({ isBare, offer, tried, busy, onYes, onNo }: Props) {
  const { before, kept } = offer;
  const [remove, setRemove] = useState(kept?.delete);
  const box = useRef<HTMLElement>(null);
  useFocusTaken(box);
  /** Somebody exported it, or it was a file by itself: its version and its name say nothing. */
  const isShared = offer.id.startsWith("shared.");
  const yes = () => onYes(remove);
  const isOther = before !== undefined && before.author !== offer.author;
  const isNewer = before && !isShared && !isOther && !before.older && before.version !== offer.version;
  const word = offer.changed ? "Use" : isNewer ? "Update" : before ? "Replace" : "Install";
  const what = offer.changed ? `${word} ${offer.title} as it is now` : `${word} ${offer.title}`;
  const from = offer.publisher
    ? `It is by ${offer.publisher}, and signed by Themely.`
    : `It says it was made by ${offer.author}.`;
  return (
    <section ref={box} aria-label={what} tabIndex={-1} className={isBare ? styles.bare : styles.question}>
      <h2>{what}?</h2>
      <p className={styles.about}>
        {isShared
          ? `It says it was made by ${offer.author}. No publisher stands behind it.`
          : `Version ${offer.version}. ${from} Its name is ${offer.id}.`}
      </p>
      {tried !== undefined && tried !== offer.version && (
        <Note kind="alert">{`You tried ${tried}. This is ${offer.version}.`}</Note>
      )}
      {offer.changed && <Note kind="alert">Its files were changed after it was installed.</Note>}
      {offer.about && <p>The author says: “{offer.about}”</p>}
      <Inside inside={offer.inside} />
      {offer.left && (
        <>
          <p>Left out:</p>
          <MayList may={offer.left} />
        </>
      )}
      {before && <Instead before={before} author={offer.author} />}
      {offer.asks.length > 0 && (
        <>
          <p>{before && !isOther ? "This version also does this:" : "What it does:"}</p>
          <MayList may={offer.asks} />
        </>
      )}
      {offer.asks.length === 0 && !before && <p>It asks for nothing.</p>}
      {offer.asks.length === 0 && before && !isOther && <p>It asks for nothing new.</p>}
      {offer.needed?.map((needed) => (
        <Needed key={needed.id} needed={needed} />
      ))}
      {offer.others.map((other) => (
        <div key={`${other.id} ${other.asks.map((ask) => ask.say)}`} title={other.id}>
          {other.works ? (
            <>
              <Note kind="alert">With this, {other.title} can also:</Note>
              <MayList may={other.asks} />
            </>
          ) : (
            <Note kind="alert">
              {other.title} doesn't work with this version. What it uses of it stays empty until you install a newer{" "}
              {other.title}, or the earlier version of this.
            </Note>
          )}
        </div>
      ))}
      {kept && (
        <fieldset disabled={busy}>
          <legend>
            {kept.title
              ? `There is data here from ${kept.title} by ${kept.author}.`
              : "There is data here from an earlier package."}{" "}
            Its connections and their keys are part of that.
          </legend>
          <Tick type="radio" name="kept" checked={remove === true} onChange={() => setRemove(true)}>
            Delete it
          </Tick>
          <Tick type="radio" name="kept" checked={remove === false} onChange={() => setRemove(false)}>
            Keep it
          </Tick>
        </fieldset>
      )}
      {(offer.moves || offer.needed?.some(({ moves }) => moves)) && (
        <p>This theme has moving parts and may contain flashing.</p>
      )}
      {offer.code && (
        <Note kind="alert">
          This package is not signed. It has code in it, and nobody can say for sure who made it.{" "}
          {offer.changed
            ? "Use it only when you know who changed it."
            : "Install it only when you trust where you got it."}
        </Note>
      )}
      <Buttons>
        <Button onClick={onNo} disabled={busy}>
          Cancel
        </Button>
        {offer.ask === "hold" ? (
          <Hold onHeld={yes} disabled={busy} again={`Press again to ${word.toLowerCase()}`}>
            Hold to {word.toLowerCase()}
          </Hold>
        ) : (
          <Button kind="main" onClick={yes} disabled={busy}>
            {word}
          </Button>
        )}
      </Buttons>
    </section>
  );
}

/** One that goes in with it. The yes is for that too. */
function Needed({ needed }: { needed: WireOfferNeeded }) {
  const { id, title, version, author, publisher, asks, before, kept, leaves } = needed;
  const isNewer = before?.author === author;
  return (
    <>
      <p>{`It needs ${title} ${version} by ${publisher}, which is installed with it.`}</p>
      {before && <Instead before={before} author={author} title={title} />}
      {asks.length > 0 && (
        <>
          <p>{`${title} ${isNewer ? "also does this now" : "does this"}:`}</p>
          <MayList may={asks} />
        </>
      )}
      {kept?.delete && (
        <Note kind="alert">
          There is data here from an earlier package called {id}. It is deleted, with its connections and their keys.
        </Note>
      )}
      {leaves?.map((other) => (
        <p key={other}>
          The {other} you have now isn't used with this {title}. If installing stops halfway, what it uses of {title}{" "}
          stays empty until you install {other} again.
        </p>
      ))}
    </>
  );
}

interface InsteadProps {
  before: NonNullable<WireOffer["before"]>;
  /** Who made the new one, by its own word, as with the one before. */
  author: string;
  title?: string;
}

/** What it replaces. Seen at once when that may not be what the user wants. */
function Instead({ before, author, title = "It" }: InsteadProps) {
  const isOther = before.author !== author;
  const say = `${title} takes the place of version ${before.version}${isOther ? `, which was made by ${before.author}` : ""}${before.older ? ", which is newer" : ""}.`;
  return isOther || before.older ? <Note kind="alert">{say}</Note> : <p>{say}</p>;
}
