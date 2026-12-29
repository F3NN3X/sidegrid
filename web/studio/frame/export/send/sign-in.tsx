import { type ReactNode, useEffect, useRef } from "react";
import { Button } from "../../../../ui/button.tsx";
import { Dialog } from "../../../../ui/dialog.tsx";
import { Note } from "../../../../ui/note.tsx";
import { useWhen } from "../../../draw/when.ts";
import styles from "./send.module.css";
import type { Sender } from "./use-sender.ts";

const open = (page: string) => void window.open(page, "_blank", "noopener");

/** Signing in to send packages, and what the account needs before it can. It goes when something can be sent. */
export function SignInToSend({ sender, onClose }: { sender: Sender; onClose: () => void }) {
  const when = useWhen();
  const { now, said, isBusy, signIn, look } = sender;
  const main = useRef<HTMLButtonElement>(null);
  const waits = now?.signIn;
  const missing = now?.missing;
  // What was pressed is gone by then, and the keys go on from what is next.
  // biome-ignore lint/correctness/useExhaustiveDependencies: each time something else is next.
  useEffect(() => main.current?.focus(), [waits?.code, missing, now?.state]);

  const next = (says: string, onClick: () => void) => (
    <Button ref={main} kind="main" disabled={isBusy} onClick={onClick}>
      {says}
    </Button>
  );
  const again = (says = "Check again") => (
    <Button disabled={isBusy} onClick={() => void look()}>
      {says}
    </Button>
  );
  const [body, buttons]: [ReactNode, ReactNode] = (() => {
    if (!now) return [<p key="wait">One moment</p>, undefined];
    if (waits)
      return [
        <>
          <p>Sign in on Themely and enter this code.</p>
          <strong className={styles.code} data-copy>
            {waits.code}
          </strong>
          <p>
            The page is <span data-copy>{waits.page.replace(/^https:\/\//, "")}</span>. The code is good until{" "}
            {when(waits.until, "time")}. When you have said yes there, it goes on here by itself.
          </p>
          <div>
            <Button disabled={isBusy} onClick={() => void signIn()}>
              Get a new code
            </Button>
          </div>
        </>,
        next("Open Themely's page", () => open(waits.page)),
      ];
    if (missing === "author")
      return [
        <p key="author">
          This account isn't an author on Themely yet. Apply there, and come back when Themely has said yes.
        </p>,
        <>
          {again()}
          {next("Become an author", () => open(now.page ?? ""))}
        </>,
      ];
    if (missing === "publisher")
      return [
        <p key="publisher">
          You have no publisher name on Themely yet. The name of each of your packages begins with it, such as{" "}
          <b>acme</b> in <b>acme.load</b>. Choose it with care: it can't be changed once a package is out.
        </p>,
        <>
          {again()}
          {next("Choose a publisher name", () => open(now.page ?? ""))}
        </>,
      ];
    if (now.state === "in")
      return now.say
        ? [<p key="in">Signed in. Themely hasn't said yet who you are.</p>, again()]
        : [
            <p key="who" role="status">
              Signed in. Asking Themely who you are…
            </p>,
            undefined,
          ];
    return [
      <>
        <p>
          You sign in on Themely's own page, in your browser. With this sign-in Sidegrid can send packages in your name,
          and nothing else. It is another one than the sign-in for what you bought.
        </p>
        <p>Sidegrid forgets it when it closes, and it ends after a day.</p>
      </>,
      next("Get a code", () => void signIn()),
    ];
  })();
  const why = said ?? now?.say;
  return (
    <Dialog
      help="own-packages/publish-on-themely"
      title="Sign in to send"
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Close</Button>
          {buttons}
        </>
      }
    >
      {body}
      {why && (
        <Note kind="alert">
          <p>{why}</p>
        </Note>
      )}
    </Dialog>
  );
}
