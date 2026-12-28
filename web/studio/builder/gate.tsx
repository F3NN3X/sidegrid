import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import type { Made } from "../files/document.ts";
import { useOnItsWay } from "../files/on-its-way.ts";
import { files } from "../files/use.ts";
import { MINE } from "../files/whole.ts";
import { say } from "../frame/messages.tsx";
import { type Loses, losersInWords, losing } from "../pick/part/lost.ts";
import { mistakesIn } from "./panel.tsx";
import { type Asked as All, together } from "./together.ts";
import type { More, Work } from "./work.ts";

interface Asked extends Pick<All, "to" | "does"> {
  more: More;
  /** What doesn't bring back what the cards chose. */
  other: "undo" | "redo";
}

/**
 * The same work, which asks before a change that does more than what is seen here: above all when a card has chosen what goes. Undo and
 * redo are such changes too.
 */
export function useGate(work: Work, around: Around) {
  const [asked, ask] = useState<Asked>();
  const isLosing = useCallback(
    (next: ReturnType<Work["now"]>) => {
      const now = work.now();
      return work.isMine && now && next ? losing(around, work.name, now, next).length > 0 : false;
    },
    [work, around],
  );
  const change = useCallback<Work["change"]>(
    (to, how, more = {}) => {
      const now = work.now();
      const next = now && to(now);
      if (!next || (!more.says?.length && !isLosing(next))) return work.change(to, how, more);
      let made: Made | undefined;
      const does = () => {
        made = work.change(to, how, more);
        return () => made?.takeBack();
      };
      ask({ to, does, more, other: "undo" });
      return undefined;
    },
    [work, isLosing],
  );
  const gated = useMemo((): Work => {
    const step = (way: "undo" | "redo", more: More) => () => {
      const other = way === "undo" ? "redo" : "undo";
      if (!isLosing(work.wouldBe(way))) return work[way]();
      const does = () => {
        work[way]();
        return work[other];
      };
      ask({ to: () => work.wouldBe(way), does, more, other });
    };
    return {
      ...work,
      change,
      undo: step("undo", { title: "Undo affects existing cards", yes: "Undo" }),
      redo: step("redo", { title: "This affects existing cards", yes: "Redo" }),
    };
  }, [work, change, isLosing]);
  const question = asked && <Question {...{ work, around, asked }} onClose={() => ask(undefined)} />;
  return { work: gated, question };
}

/** The first thing the checker finds wrong in it, in its words, that `besides` hasn't got already. */
async function wrongIn(work: Work, ...[next, besides]: Parameters<All["check"]>): Promise<string | undefined> {
  const [now, had] = await Promise.all([mistakesIn(work, next), besides ? mistakesIn(work, besides) : []]);
  const wrong = now.find((one) => !had.some(({ at, problem }) => at === one.at && problem === one.problem));
  return wrong && `${wrong.problem}${wrong.at && ` (${wrong.at})`}.`;
}

interface QuestionProps {
  work: Work;
  around: Around;
  asked: Asked;
  onClose: () => void;
}

const IS_AWAY =
  "Sidegrid isn't responding. Changes resume when it reconnects. If you close this window, no changes are applied.";

function Question({ work, around, asked, onClose }: QuestionProps) {
  const { to, does, more, other } = asked;
  const { isBusy, isAway, isHeld, isOpen, begin, onAway, end } = useOnItsWay();
  // As it is by now: a card can choose something while this is open, or have done so a moment before.
  const now = useMemo((): readonly Loses[] => {
    const next = to(work.widget);
    return next && work.isMine ? losing(around, work.name, work.widget, next) : [];
  }, [to, around, work.widget, work.name, work.isMine]);
  // While it is done less and less of it is left to say.
  const last = useRef(now);
  if (!isBusy) last.current = now;
  const lost = last.current;
  const [why, setWhy] = useState<string>();
  /** Closed, by whatever way, it is over: what was done of it is taken back. */
  const over = useRef<AbortController>(undefined);
  useEffect(() => () => over.current?.abort(), []);
  const submit = async () => {
    if (isBusy) return;
    if (!work.isMine) {
      onClose();
      return void does();
    }
    const stop = new AbortController();
    over.current = stop;
    begin();
    setWhy(undefined);
    const screens = [...around.screens.values()].flatMap(({ name, doc }) =>
      name.startsWith(MINE) ? [{ id: name.slice(MINE.length), title: doc?.title ?? name.slice(MINE.length) }] : [],
    );
    const { name } = work;
    const not = await together({
      ...{ files, name, screens, to, does, onAway },
      told: lost.map(({ id }) => id),
      check: (...asked) => wrongIn(work, ...asked),
      signal: stop.signal,
      tell: say,
    });
    if (!isOpen.current) return not && say(`No changes applied. ${not}`);
    if (not === undefined) return onClose();
    end();
    setWhy(not);
  };
  return (
    <Dialog
      title={more.title ?? "This affects existing cards"}
      onClose={() => isHeld || onClose()}
      foot={
        <>
          <Button onClick={onClose} disabled={isHeld}>
            {isAway ? "Close" : "Cancel"}
          </Button>
          <Button kind="main" disabled={isBusy} onClick={() => void submit()}>
            {more.yes ?? "Apply changes"}
          </Button>
        </>
      }
    >
      {more.says?.map((words) => (
        <p key={words}>{words}</p>
      ))}
      {lost.length > 0 && (
        <Note>
          <p>{`Cards on ${losersInWords(lost)} have chosen something that goes with this. They show it as it comes then, and ${other} here doesn't bring back what they chose.`}</p>
        </Note>
      )}
      {isAway && <Note kind="alert">{IS_AWAY}</Note>}
      {why && <Note kind="alert">{why}</Note>}
    </Dialog>
  );
}
