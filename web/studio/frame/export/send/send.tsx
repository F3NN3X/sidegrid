// Something of the user's own goes to Themely, in four steps: signing in, what it says of itself, what is in it and what happens then, and how
// it stands after that. Nothing is sent before the last button.
import { type FormEvent, useCallback, useEffect, useId, useRef, useState } from "react";
import type { WireSendAbout, WireSendLook, WireSent, WireSentAll } from "../../../../formats/types.ts";
import { Button, Buttons } from "../../../../ui/button.tsx";
import { Dialog } from "../../../../ui/dialog.tsx";
import { files } from "../../../files/use.ts";
import { ask, send } from "../../../server.ts";
import { type Said, whyNot } from "../../open/offer.ts";
import { Why } from "../../open/why.tsx";
import { useUnsaved } from "../../unsaved.tsx";
import { About, type Filled, filledIn } from "./about.tsx";
import { asAsked, type Chosen, isAsSeen, NOTHING } from "./choices.tsx";
import { Look, sendsAs } from "./look.tsx";
import styles from "./send.module.css";
import { SignInToSend } from "./sign-in.tsx";
import { Pages, Stands } from "./stands.tsx";
import type { Thing } from "./thing.ts";
import { useSender } from "./use-sender.ts";

/** How it stands is asked this often after it was sent, for so long. */
const EVERY = 15_000;
const LASTS = 10 * 60_000;
const said = (say: string): Said => ({ code: "", say, problems: [], more: 0 });
const GONE = said("Server not responding. Try again.");
const UNSAVED = said("Recent changes aren't saved. Check the status at the top before sending.");

/** Asks how it stands from the moment it was sent. */
function useStanding(sent: WireSent | undefined): WireSent | undefined {
  const [now, setNow] = useState<WireSent>();
  const id = sent?.id;
  useEffect(() => {
    if (id === undefined) return;
    const since = Date.now();
    const look = async () => {
      const answer = await ask(`/api/sent?${new URLSearchParams({ now: "true", id })}`).catch(() => undefined);
      if (!answer?.ok) return;
      const { sent: all } = (await answer.json()) as WireSentAll;
      setNow(all.find((own) => own.id === id));
    };
    // biome-ignore lint/style/noRestrictedGlobals: it ends by itself.
    const timer = setInterval(() => (Date.now() - since < LASTS ? void look() : clearInterval(timer)), EVERY);
    return () => clearInterval(timer);
  }, [id]);
  return now ?? sent;
}

export default function SendToThemely({ thing, onClose }: { thing: Thing; onClose: () => void }) {
  const sender = useSender();
  const { isReady, now, signOut, look: lookWho } = sender;
  const [about, setAbout] = useState<WireSendAbout>();
  const [filled, setFilled] = useState<Filled>();
  const [look, setLook] = useState<WireSendLook>();
  const [isMine, setMine] = useState(false);
  /** What of it goes that only its author can say yes to: as it is ticked now, and as it was looked at. */
  const [chosen, setChosen] = useState<Chosen>(NOTHING);
  const [seen, setSeen] = useState<Chosen>(NOTHING);
  const [sent, setSent] = useState<WireSent>();
  const [why, setWhy] = useState<Said>();
  /** The name on Themely that the author says is this thing's. */
  const [isNext, setNext] = useState<string>();
  const [isBusy, setBusy] = useState(false);
  const stands = useStanding(sent);
  const form = useId();
  const main = useRef<HTMLButtonElement>(null);
  const isSaved = useUnsaved(
    "send",
    () => about !== undefined && filled !== undefined && sent === undefined && isTyped(),
  );
  const isTyped = () => JSON.stringify(filled) !== JSON.stringify(about && filledIn(about));

  const { kind, name } = thing;
  /** Does it, and says why when it isn't done. */
  const act = useCallback(
    async <T,>(doing: () => Promise<Response>): Promise<T | undefined> => {
      setBusy(true);
      setWhy(undefined);
      try {
        const answer = await doing();
        if (answer.ok) return (await answer.json()) as T;
        const no = await whyNot(answer);
        setWhy(no);
        // The first step is where that is mended.
        if (no.code === "send-sign-in") void lookWho();
        if (no.code === "send-look") setLook(undefined);
      } catch {
        setWhy(GONE);
      } finally {
        setBusy(false);
      }
      return undefined;
    },
    [lookWho],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: once, when somebody is signed in. What is typed after that stays.
  useEffect(() => {
    if (!isReady || about) return;
    const query = new URLSearchParams({ kind, name });
    void act<WireSendAbout>(() => ask(`/api/send/about?${query}`)).then((told) => {
      if (!told) return;
      setAbout(told);
      setFilled(filledIn(told));
    });
  }, [isReady]);
  // The server has what was looked at only as long as the sign-in, and another one can be somebody else's.
  useEffect(() => {
    if (!isReady) setLook(undefined);
  }, [isReady]);
  // What it is drawn from isn't kept longer than it is seen.
  const drawn = look?.drawn?.key;
  useEffect(() => {
    if (drawn === undefined) return;
    return () => void ask(`/api/market-try/${drawn}`, { method: "DELETE", keepalive: true }).catch(() => {});
  }, [drawn]);
  // It can be far below what is seen.
  const no = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (why) no.current?.scrollIntoView({ block: "nearest" });
  }, [why]);
  const step = sent ? "sent" : look ? "look" : "about";
  // What was pressed is gone by then.
  // biome-ignore lint/correctness/useExhaustiveDependencies: each time another step is there.
  useEffect(() => main.current?.focus({ preventScroll: true }), [step]);

  if (!isReady && !sent) return <SignInToSend sender={sender} onClose={onClose} />;

  const lookAt = async (next = isNext) => {
    if (!filled) return;
    if (!(await files.flush())) return setWhy(UNSAVED);
    const { credits, ...rest } = filled;
    const lines = credits.split("\n").map((line) => line.trim());
    const short = rest.short.trim();
    const own = kind !== "package" && { chosen: asAsked(chosen) };
    const asked = { kind, name, ...rest, short, credits: lines.filter(Boolean), next: next === short, ...own };
    setNext(next);
    setMine(false);
    const told = await act<WireSendLook>(() => send("POST", "/api/send/look", asked));
    setSeen(chosen);
    setLook(told);
  };
  const onLook = (event: FormEvent) => {
    event.preventDefault();
    void lookAt();
  };
  const onSend = async () => {
    if (!look) return;
    const told = await act<WireSent>(() => send("POST", `/api/send/${look.look}`, { mine: isMine }));
    if (!told) return;
    isSaved();
    setSent(told);
  };

  const foot = () => {
    if (stands)
      return (
        <>
          <Button
            onClick={() => {
              void signOut();
              onClose();
            }}
          >
            Sign out
          </Button>
          <Pages sent={stands} />
          <Button ref={main} kind="main" onClick={onClose}>
            Close
          </Button>
        </>
      );
    if (look)
      return (
        <>
          <Button disabled={isBusy} onClick={() => setLook(undefined)}>
            Back
          </Button>
          {isAsSeen(chosen, seen) ? (
            <Button
              ref={main}
              kind="main"
              disabled={isBusy || look.stops || look.waits || (look.others && !isMine)}
              onClick={() => void onSend()}
            >
              {isBusy ? "Sending…" : sendsAs(look)}
            </Button>
          ) : (
            <Button kind="main" disabled={isBusy} onClick={() => void lookAt()}>
              {isBusy ? "Checking…" : "Look again"}
            </Button>
          )}
        </>
      );
    return (
      <>
        <Button onClick={onClose}>Cancel</Button>
        <Button ref={main} kind="main" type="submit" form={form} disabled={isBusy || !filled}>
          {isBusy && filled ? "Checking…" : "Next"}
        </Button>
      </>
    );
  };
  return (
    <Dialog
      help="own-packages/publish-on-themely"
      title={stands ? "Sent to Themely" : "Send to Themely"}
      onClose={onClose}
      foot={foot()}
    >
      <div className={styles.step}>
        {stands ? (
          <>
            <p>{`${stands.title} ${stands.version} was sent as ${stands.id}.`}</p>
            <Stands sent={stands} />
            <p className={styles.dim}>
              How it stands is under Marketplace › Yours too. You stay signed in to send until Sidegrid closes, for a
              day at most.
            </p>
          </>
        ) : look ? (
          <Look {...{ look, isMine, chosen }} isOld={!isAsSeen(chosen, seen)} onMine={setMine} onChoose={setChosen} />
        ) : (
          <form id={form} className={styles.step} onSubmit={onLook}>
            {about && filled && now?.publisher ? (
              <About
                {...{ about, filled }}
                publisher={now.publisher}
                onFill={(more) => setFilled((before) => before && { ...before, ...more })}
              />
            ) : (
              !why && <p>One moment</p>
            )}
          </form>
        )}
        {why && (
          <div ref={no} className={styles.no}>
            <Why said={why} />
            {why.code === "send-next" && (
              <Buttons>
                <Button disabled={isBusy} onClick={() => void lookAt(filled?.short.trim())}>
                  Yes, it's the next version
                </Button>
                {!about?.fixed && (
                  <Button
                    disabled={isBusy}
                    onClick={() => {
                      setWhy(undefined);
                      document.getElementById(form)?.querySelector<HTMLInputElement>("[data-short]")?.focus();
                    }}
                  >
                    Choose another name
                  </Button>
                )}
              </Buttons>
            )}
          </div>
        )}
      </div>
    </Dialog>
  );
}
