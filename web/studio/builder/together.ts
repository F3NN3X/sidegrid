// A change of a widget that takes something from cards too: all of it is done, or none of it, and what is said is so.
import type { Screen, Widget } from "../../formats/types.ts";
import type { Doc, Made, State } from "../files/document.ts";
import type { Files } from "../files/files.ts";
import { MINE } from "../files/names.ts";
import { settled } from "../files/settled.ts";
import { fitted, type Loses, losing, onCards } from "../pick/part/lost.ts";

export interface Asked {
  files: Pick<Files, "open">;
  /** The widget, such as `mine/my-cpu`. */
  name: string;
  /** All of the user's screens, by their ids. */
  screens: readonly { id: string; title: string }[];
  /** The ids of those that the user was told of. */
  told: readonly string[];
  /** The widget as it will be. Undefined: what it was for is gone. */
  to: (now: Widget) => Widget | undefined;
  /** Does it to the widget. What takes that back. */
  does: () => () => void;
  /** What the checker finds wrong in it that `besides` hasn't got already. Undefined: nothing. */
  check: (next: Widget, besides?: Widget) => Promise<string | undefined>;
  /** The server went away. It goes on when it is back, or ends with `signal`. */
  onAway: () => void;
  signal: AbortSignal;
  /** Says how it is with something that could only be told after the answer was given. */
  tell: (text: string) => void;
}

const IS_GONE = "What this was for was taken away or changed somewhere else, so nothing is done.";
const listed = (all: readonly { title: string }[]) => all.map(({ title }) => title).join(" and ");

/** Why it isn't in the file. Undefined: it is. */
function whyNot({ is, why, findings }: State<object>): string | undefined {
  if (is === "saved" || is === "late") return undefined;
  const wrong = is === "refused" && findings.find(({ level }) => level === "error");
  return wrong ? `${wrong.problem} (${wrong.at}).` : (why ?? "Can't save right now. Try again.");
}

/** A screen that was changed for it. */
interface Card {
  title: string;
  file: Doc<Screen>;
  made: Made;
  /** The server said that it didn't save it. */
  isRefused?: boolean;
}

/** Whether something that was changed in it found another one there since `before`. */
const isLeft = (before: State<object>["said"], { said }: State<object>) =>
  said !== before && (said?.about === "left" || said?.about === "dropped");

/** Gives the cards back what they had chosen. What of that isn't so, in words. */
async function cardsBack(cards: readonly Card[]): Promise<string[]> {
  const all = cards.map(({ title, file, made, isRefused }) => {
    const { said } = file.state();
    // All of them before anything is waited for: what isn't saved yet never is.
    made.takeBack();
    return { title, file, said, isRefused, isLeft: isLeft(said, file.state()) };
  });
  await Promise.all(all.map(({ file }) => file.flush()));
  const changed = all.filter((one) => !one.isRefused);
  const isLater = ({ file }: { file: Doc<Screen> }) => ["gone", "waiting"].includes(file.state().is);
  const later = changed.filter(isLater);
  const refused = changed.filter((one) => !isLater(one) && whyNot(one.file.state()) !== undefined);
  const others = changed.filter((one) => !later.includes(one) && !refused.includes(one));
  const lost = others.filter((one) => one.isLeft || isLeft(one.said, one.file.state()));
  return [
    later.length > 0 && `The cards on ${listed(later)} get back what they had chosen as soon as that can be saved.`,
    ...refused.map(
      ({ title, file }) => `The cards on ${title} can't get back what they had chosen. ${whyNot(file.state())}`,
    ),
    lost.length > 0 &&
      `${listed(lost)} was changed somewhere else meanwhile, so the cards there didn't get back all that they had chosen. Look at them.`,
  ].filter((one) => typeof one === "string");
}

/** Why nothing is done, with what isn't as it was all the same. Undefined: all of it is done. Empty: it was ended, and all is as it was. */
export async function together(asked: Asked): Promise<string | undefined> {
  const { files, name, screens, told, to, does, check, onAway, signal, tell } = asked;
  const waits = (is: "gone" | "waiting") => {
    if (is === "gone") onAway();
    return is === "gone";
  };
  const widget = files.open("widgets", name.slice(MINE.length));
  const all = screens.map((one) => ({ ...one, file: files.open("screens", one.id) }));
  // They are only read again while somebody listens.
  const ends = [widget.listen(() => {}), ...all.map(({ file }) => file.listen(() => {}))];
  const cards: Card[] = [];
  let takeBack: (() => void) | undefined;
  const back = async (why: string): Promise<string> => {
    // The widget first: no screen is saved with a choice that its widget hasn't got.
    takeBack?.();
    if (takeBack) await widget.flush();
    if (takeBack && widget.state().is === "gone") {
      // Nobody knows whether it was saved before.
      void settled(widget, { waits: () => true })
        .then(() => cardsBack(cards))
        .then((left) => left.length > 0 && tell(left.join(" ")));
      return `${why} The cards on ${listed(cards)} get back what they had chosen as soon as Sidegrid answers.`.trim();
    }
    return [why, ...(await cardsBack(cards))].filter(Boolean).join(" ");
  };
  try {
    // As the server has them, and not as they were held here since they were last looked at.
    await Promise.all([widget.flush(), ...all.map(({ file }) => file.flush())]);
    const [{ doc: before }] = await Promise.all([
      settled(widget, { waits, signal }),
      ...all.map(({ file }) => settled(file, { waits, signal })),
    ]);
    if (signal.aborted) return "";
    const next = before && to(before);
    if (!before || !next) return IS_GONE;
    const now = all.map(({ id, file }) => ({ files: [], name: MINE + id, doc: file.state().doc }));
    const lost = losing({ screens: new Map(now.map((one) => [one.name, one])) }, name, before, next);
    const isLost = (id: string) => lost.some((one: Loses) => one.id === id);
    if (lost.some(({ id }) => !told.includes(id)))
      return `Something was chosen on ${listed(lost.filter(({ id }) => !told.includes(id)))} a moment ago, so nothing is done. Look again whether you want it.`;
    const its = all.filter(({ id, file }) => {
      const { is, doc } = file.state();
      return isLost(id) || (told.includes(id) && !doc && is !== "missing");
    });
    const cannot = (title: string, trouble: string) => `${title} can't be changed, so nothing is done. ${trouble}`;
    for (const { title, file } of its) {
      const trouble = whyNot(file.state());
      if (trouble) return cannot(title, trouble);
    }
    // With no card in it, what was wrong before is no reason: such a widget waits, and nothing is lost.
    const besides = its.length > 0 ? undefined : before;
    const found = await check(next, besides).then(
      (wrong) => ({ wrong }),
      () => undefined,
    );
    if (signal.aborted) return "";
    if (!found) return "Sidegrid isn't responding. Check your widgets before retrying.";
    if (found.wrong) return `Couldn't save widget. No changes applied. ${found.wrong}`;
    // First the cards: one without a choice is right with the widget as it was too, and one with a choice that is gone never is.
    for (const { title, file } of its) {
      const card: Card = { title, file, made: file.change((one) => onCards(one, name, (card) => fitted(card, next))) };
      cards.push(card);
      const state = await settled(file, { waits, signal });
      if (signal.aborted) return await back("");
      const trouble = state.is === "missing" ? undefined : whyNot(state);
      if (!trouble) continue;
      card.isRefused = true;
      return await back(cannot(title, trouble));
    }
    const { doc: was, said } = widget.state();
    const undoes = does();
    // It made no difference, so there is nothing of it to take back.
    if (widget.state().doc === was) return await back(IS_GONE);
    takeBack = undoes;
    if (its.length === 0) return undefined;
    const state = await settled(widget, { waits, signal });
    if (signal.aborted) return await back("");
    if (!state.doc || isLeft(said, state)) return await back(IS_GONE);
    const trouble = whyNot(state);
    return trouble && (await back(`Couldn't save widget. No changes applied. ${trouble}`));
  } finally {
    for (const end of ends) end();
  }
}
