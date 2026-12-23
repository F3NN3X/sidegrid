import type { WireMarketPackage } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { priceOf } from "../words.ts";
import { sayStanding, standingOf } from "./standing.ts";
import type { Account } from "./use-account.ts";

interface Props {
  one: WireMarketPackage;
  account: Account;
  isHere: boolean;
  /** There is something of it to install. */
  isWanted: boolean;
  /** Opens the account, which says why it is needed for this one. */
  onSignIn: () => void;
}

/** What is to be said and done of a package that costs something, before it can be installed. */
export function Paid({ one, account, isHere, isWanted, onSignIn }: Props) {
  const { now, said, isBusy, buying, look, buy } = account;
  const standing = standingOf(one, now);
  const price = priceOf(one);
  const costs = `${one.title} costs ${price}.`;
  if (!standing) return <p>{costs}</p>;
  if (standing === "bought") return <p>{sayStanding(standing, isHere)}</p>;
  const isIn = now?.state === "in";
  const why = said ?? (isIn ? now.say : undefined);
  return (
    <>
      <Note>
        <p>{costs}</p>
        <p>{sayStanding(standing, isHere)}</p>
      </Note>
      {buying === one.id && (
        <Note kind="status">
          <p>Buy it on the page that opened in your browser. After that you can install it here.</p>
        </Note>
      )}
      {why && (
        <Note kind="alert">
          <p>{why}</p>
        </Note>
      )}
      {isWanted && standing === "again" && (
        <Buttons>
          <Button kind="main" onClick={onSignIn}>
            Sign in again
          </Button>
        </Buttons>
      )}
      {isWanted && standing !== "again" && (
        <Buttons>
          <Button kind="main" disabled={!one.shown?.url} onClick={() => (isIn ? buy(one) : onSignIn())}>
            {`Buy on Themely for ${price}`}
          </Button>
          <Button disabled={isBusy} onClick={() => (isIn ? void look(true) : onSignIn())}>
            {isBusy ? "Asking Themely…" : "I bought it already"}
          </Button>
        </Buttons>
      )}
    </>
  );
}
