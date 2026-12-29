// How a version that was sent stands, in the same words wherever that is said.
import type { WireSent } from "../../../../formats/types.ts";
import { Button } from "../../../../ui/button.tsx";
import { Dot, type State } from "../../../../ui/dot.tsx";
import styles from "./send.module.css";

const STANDS: Record<WireSent["state"], { state: State; title: string; about: string }> = {
  unknown: {
    state: "warn",
    title: "Not known whether it arrived",
    about:
      "The connection broke off while it was sent. While you are signed in to send, Themely is asked whether it has it.",
  },
  lost: { state: "bad", title: "Didn't arrive", about: "Themely doesn't have it. Send it again." },
  checking: {
    state: "none",
    title: "Being checked",
    about: "Themely's program looks at it. That takes a few minutes.",
  },
  person: {
    state: "warn",
    title: "Waits for a person",
    about: "Somebody at Themely looks at it before anybody gets it.",
  },
  accepted: {
    state: "ok",
    title: "Accepted, not public yet",
    about: "Nobody sees it before you publish its page on Themely.",
  },
  live: { state: "ok", title: "Live", about: "Everybody can get it." },
  refused: { state: "bad", title: "Not accepted", about: "Themely gave no reason." },
  pulled: { state: "bad", title: "Withdrawn", about: "It is off for everybody who has it." },
};

/** What it is now, in two lines. */
export function Stands({ sent }: { sent: WireSent }) {
  const { state, title, about } = STANDS[sent.state];
  return (
    <p className={styles.stands} role="status">
      <b>
        <Dot state={state} />
        {title}
      </b>
      <span>{sent.why ?? about}</span>
    </p>
  );
}

/** Where its author goes on with it: a page that nobody sees yet has to be filled in first. */
export function Pages({ sent }: { sent: WireSent }) {
  const { page, edit, title, state } = sent;
  const isOver = state === "refused" || state === "pulled" || state === "lost";
  const to = (address: string) => () => void window.open(address, "_blank", "noopener");
  return (
    <>
      {edit && !page && !isOver && (
        <Button aria-label={`Add pictures, text and a price for ${title}`} onClick={to(edit)}>
          Add pictures, text and a price
        </Button>
      )}
      {page && (
        <Button aria-label={`Open ${title} on Themely`} onClick={to(page)}>
          Open on Themely
        </Button>
      )}
    </>
  );
}
