import { useState } from "react";
import type { WireMay, WireOffer } from "../formats/types.ts";
import { Hold } from "./hold.tsx";

/** What a package may do. What a command sends stands small under it. */
export function MayList({ may }: { may: WireMay[] }) {
  return (
    <ul>
      {may.map(({ say, more }) => (
        <li key={`${say} ${more}`}>
          {say}
          {more && (
            <>
              <br />
              <small>{more}</small>
            </>
          )}
        </li>
      ))}
    </ul>
  );
}

interface Props {
  offer: WireOffer;
  /** It is being installed. */
  busy: boolean;
  /** `remove`: what an earlier package of its name kept goes. Left out when there is nothing. */
  onYes: (remove?: boolean) => void;
  onNo: () => void;
}

/** What the user is asked before a package is installed. */
export function PackageQuestion({ offer, busy, onYes, onNo }: Props) {
  const { before, kept } = offer;
  const [remove, setRemove] = useState(kept?.delete);
  const yes = () => onYes(remove);
  const isOther = before !== undefined && before.author !== offer.author;
  const word = offer.changed ? "Use" : before ? "Replace" : "Install";
  const what = offer.changed ? `${word} ${offer.title} as it is now` : `${word} ${offer.title}`;
  return (
    <section aria-label={what} className="question">
      <h3>{what}?</h3>
      <p>
        Version {offer.version}. It says it was made by {offer.author}. Its name is {offer.id}.
      </p>
      {offer.changed && <p role="alert">Its files were changed after it was installed.</p>}
      {offer.about && <p>The author says: “{offer.about}”</p>}
      {before && (
        <p role={isOther || before.older ? "alert" : undefined}>
          It takes the place of version {before.version}
          {isOther && `, which was made by ${before.author}`}
          {before.older && ", which is newer"}.
        </p>
      )}
      {offer.asks.length > 0 && (
        <>
          <p>{before && !isOther ? "This version also does this:" : "What it does:"}</p>
          <MayList may={offer.asks} />
        </>
      )}
      {offer.asks.length === 0 && before && !isOther && <p>It asks for nothing new.</p>}
      {offer.others.map((other) => (
        <div key={other.id} title={other.id}>
          {other.works ? (
            <>
              <p role="alert">With this, {other.title} can also:</p>
              <MayList may={other.asks} />
            </>
          ) : (
            <p role="alert">
              {other.title} doesn't work with this version. What it uses of it stays empty until you install a newer{" "}
              {other.title}, or the earlier version of this.
            </p>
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
          <label>
            <input type="radio" name="kept" checked={remove === true} onChange={() => setRemove(true)} /> Delete it
          </label>{" "}
          <label>
            <input type="radio" name="kept" checked={remove === false} onChange={() => setRemove(false)} /> Keep it
          </label>
        </fieldset>
      )}
      {offer.moves && <p>This theme has moving parts and may contain flashing.</p>}
      {offer.code && (
        <p role="alert">
          This package is not signed. It has code in it, and nobody can say for sure who made it.{" "}
          {offer.changed
            ? "Use it only when you know who changed it."
            : "Install it only when you trust where you got it."}
        </p>
      )}
      <p>
        {offer.ask === "hold" ? (
          <Hold onHeld={yes} disabled={busy} again={`Press again to ${word.toLowerCase()}`}>
            Hold to {word.toLowerCase()}
          </Hold>
        ) : (
          <button type="button" onClick={yes} disabled={busy}>
            {word}
          </button>
        )}{" "}
        <button type="button" onClick={onNo} disabled={busy}>
          Cancel
        </button>
      </p>
    </section>
  );
}
