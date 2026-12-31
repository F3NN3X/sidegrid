import { type ReactNode, useEffect, useRef, useState } from "react";
import type { WireMarketPackage } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { useWhen } from "../../draw/when.ts";
import code from "../../frame/export/send/send.module.css";
import { priceOf } from "../words.ts";
import styles from "./account.module.css";
import type { Account } from "./use-account.ts";

/** Where the user takes a sign-in back on Themely. */
const APPS = "https://themely.dev/account/settings/security";

/** The button for it in the corner of the Marketplace. */
export function AccountButton({ account: { now }, onOpen }: { account: Account; onOpen: () => void }) {
  if (!now) return null;
  // A sign-in that may not see the user's lists is said here too, not only where they would be.
  const state = now.state === "in" && now.noLibrary ? "again" : now.state;
  const says = { out: "Sign in to Themely", in: "Signed in to Themely", again: "Sign in to Themely again" };
  return (
    <Button icon={state === "again" ? "alert" : undefined} onClick={onOpen}>
      {says[state]}
    </Button>
  );
}

interface Props {
  account: Account;
  /** What the user wants to buy: it is why they are asked to sign in. */
  wanted?: WireMarketPackage;
  /** All there is on Themely. */
  packages: readonly WireMarketPackage[];
  /** Gets it: the question comes next. Left out: it can't be installed now. */
  onGet?: (one: WireMarketPackage) => void;
  /** Shows one of those that were bought. */
  onShow: (id: string) => void;
  onClose: () => void;
}

/** Signing in to Themely with a code, what Sidegrid sees of the account, what it bought, and signing out. */
export function AccountDialog({ account, wanted, packages, onGet, onShow, onClose }: Props) {
  const when = useWhen();
  const { now, said, isBusy, signIn, signOut, look, buy } = account;
  const [isLeft, setLeft] = useState(false);
  const [isLeaving, setLeaving] = useState(false);
  const main = useRef<HTMLButtonElement>(null);
  const waits = now?.signIn;
  const isIn = now?.state === "in" && !waits;
  const isKnown = isIn && (now.asked !== undefined || now.say !== undefined || said !== undefined);
  const phase = waits ? waits.code : isIn ? `in ${isKnown}` : now?.state;
  // What was pressed is gone by then, and the keys go on from what is next.
  // biome-ignore lint/correctness/useExhaustiveDependencies: each time something else is next.
  useEffect(() => main.current?.focus(), [phase]);
  const isBought = isIn && wanted !== undefined && now.packages.includes(wanted.id);
  const why = said ?? now?.say;
  const again = now?.state === "again";

  const title = () => {
    if (isIn || isLeft) return "Your Themely account";
    if (wanted && !again) return `Sign in to buy ${wanted.title}`;
    return again ? "Sign in to Themely again" : "Sign in to Themely";
  };
  const begin = () => {
    setLeft(false);
    void signIn();
  };
  const leave = async () => {
    setLeaving(true);
    setLeft(await signOut());
    setLeaving(false);
  };

  const body = (): ReactNode => {
    if (!now) return <p>One moment</p>;
    if (waits)
      return (
        <>
          <p>Sign in on Themely and enter this code.</p>
          <strong className={code.code} data-copy>
            {waits.code}
          </strong>
          <p>
            The page is <span data-copy>{waits.page.replace(/^https:\/\//, "")}</span>. The code is good until{" "}
            {when(waits.until, "time")}. When you have said yes there, it goes on here by itself.
          </p>
          <div>
            <Button disabled={isBusy} onClick={begin}>
              Get a new code
            </Button>
          </div>
        </>
      );
    if (isIn) {
      if (!isKnown) return <p role="status">Signed in. Checking purchases…</p>;
      return (
        <>
          <p role="status">You are signed in on this PC.</p>
          {!wanted && now.library && (
            <p>
              Sidegrid can see your purchases, favourites and downloads. What you install while you are signed in is
              added to your downloads on Themely.
            </p>
          )}
          {!wanted && now.noLibrary && (
            <>
              <p>
                Sidegrid can see your purchases. You signed in before it could also ask for your favourites and
                downloads: sign in again to have them here.
              </p>
              <div>
                <Button disabled={isBusy} onClick={begin}>
                  Sign in again
                </Button>
              </div>
            </>
          )}
          {wanted && (
            <p>
              {isBought
                ? `You own ${wanted.title}.`
                : `Buy ${wanted.title} on Themely in your browser to use it with this account.`}
            </p>
          )}
          {!wanted && now.asked !== undefined && <Bought ids={now.packages} {...{ packages, onShow }} />}
        </>
      );
    }
    if (isLeft)
      return (
        <>
          <p role="status">Signed out on this PC. Installed packages still work.</p>
          <p>
            On Themely, Sidegrid is still among your connected apps. You can remove it there, under Account settings,
            Security, Connected apps.
          </p>
          <a href={APPS} target="_blank" rel="noreferrer">
            Open connected apps
          </a>
        </>
      );
    if (again) return <p>Your session expired or access was revoked. Installed packages still work. Sign in again.</p>;
    return (
      <>
        <p>
          {wanted
            ? `${wanted.title} costs ${priceOf(wanted)}. Before you buy it, Sidegrid has to know which account is yours, so that it can install what you paid for.`
            : "Sign in to install what you bought on Themely, and to have your favourites and downloads here."}
        </p>
        <p>
          You sign in on Themely's own page, in your browser. Sidegrid can then download what you bought, and see your
          favourites and what you downloaded. It can't buy anything, and never sees your password or a card.
        </p>
        <p>What you install while you are signed in is added to your downloads on Themely.</p>
      </>
    );
  };

  const foot = (): ReactNode => {
    const close = (says: string, isMain = false) => (
      <Button ref={isMain ? main : undefined} onClick={onClose}>
        {says}
      </Button>
    );
    const next = (says: string, onClick: () => void) => (
      <Button ref={main} kind="main" disabled={isBusy} onClick={onClick}>
        {says}
      </Button>
    );
    if (!now) return close("Close");
    if (waits)
      return (
        <>
          {close("Close")}
          {next("Open Themely's page", () => void window.open(waits.page, "_blank", "noopener"))}
        </>
      );
    if (isIn) {
      const last = () => {
        if (!wanted || !isKnown) return close("Close", true);
        if (isBought && onGet)
          return next("Install", () => {
            onClose();
            onGet(wanted);
          });
        if (isBought || !wanted.shown?.url) return close("Close", true);
        return next("Buy on Themely", () => {
          buy(wanted);
          onClose();
        });
      };
      return (
        <>
          <Button disabled={isLeaving} onClick={() => void leave()}>
            Sign out
          </Button>
          {isKnown && !isBought && (
            <Button disabled={isBusy} onClick={() => void look(true)}>
              {isBusy ? "Connecting to Themely…" : "Check again"}
            </Button>
          )}
          {last()}
        </>
      );
    }
    if (isLeft) return close("Close", true);
    return (
      <>
        {close("Not now")}
        {next(again ? "Sign in again" : "Get a code", begin)}
      </>
    );
  };

  return (
    <Dialog help="packages/buy-one" title={title()} onClose={onClose} foot={foot()}>
      {body()}
      {why && !isLeft && (
        <Note kind="alert">
          <p>{why}</p>
        </Note>
      )}
    </Dialog>
  );
}

function Bought({ ids, packages, onShow }: { ids: string[] } & Pick<Props, "packages" | "onShow">) {
  if (ids.length === 0) return <p>This account hasn't bought anything yet.</p>;
  return (
    <section aria-label="Purchases" className={styles.bought}>
      <h3>Purchases</h3>
      <ul>
        {ids.map((id) => {
          const one = packages.find((own) => own.id === id);
          return (
            <li key={id}>
              {one ? <Button onClick={() => onShow(id)}>{one.title}</Button> : `${id}, currently unavailable`}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
