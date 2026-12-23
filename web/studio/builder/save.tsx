import { useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import { IS_AWAY, useOnItsWay } from "../files/on-its-way.ts";
import { LONGEST, MINE } from "../files/whole.ts";
import { say } from "../frame/messages.tsx";
import { useUnsaved } from "../frame/unsaved.tsx";
import { fitted } from "../pick/part/lost.ts";
import { sourceFor } from "../pick/part/put.ts";
import type { Draft } from "./draft.ts";
import { type From, make } from "./make.ts";
import type { Work } from "./work.ts";

interface Props {
  work: Work;
  draft: Draft;
  around: Around;
  /** The card the user came from. It gets the new one. */
  card: From | undefined;
  /** It is there. Nothing goes there by itself when the user has left meanwhile. */
  onMade: (name: string) => void;
  onClose: () => void;
}

/** The first save of a widget that is somebody else's: it becomes one of the user's own, with a name. */
export function SaveQuestion({ work, draft, around, card, onMade, onClose }: Props) {
  const { name: from, widget } = work;
  const was = around.widgets.get(from)?.doc?.title ?? widget.title;
  // A name that was given here already is the one.
  const [first] = useState(() => (widget.title === was ? `My ${was}`.slice(0, LONGEST) : widget.title));
  const [title, setTitle] = useState(first);
  const isMade = useUnsaved("name", () => title !== first);
  const { isBusy, isAway, isHeld, isOpen, begin, onAway, end } = useOnItsWay();
  const [why, setWhy] = useState<string>();
  const name = title.trim();
  const submit = async () => {
    if (!name || isBusy) return;
    begin();
    setWhy(undefined);
    const made = await make({ from, title: name, whole: draft.whole(), card, around, onAway });
    if ("why" in made) {
      if (!isOpen.current) return say(`${name} isn't made: ${made.why}`);
      end();
      return setWhy(`It isn't made: ${made.why}`);
    }
    // Closed meanwhile: what is changed here goes on being only here.
    const [is, then] = isOpen.current
      ? ["saved", "From now on every change is saved at once."]
      : ["made", "You find it in Widgets."];
    say(made.trouble ? `${name} is made, and is yours. ${made.trouble}` : `${name} is ${is}, and is yours. ${then}`);
    if (!isOpen.current) return;
    isMade();
    onMade(made.name);
  };
  const close = () => isHeld || onClose();
  const own = card && around.screens.get(MINE + card.screen)?.doc?.pages.flatMap(({ cards }) => cards);
  const its = own?.find(({ id }) => id === card?.card);
  const source = sourceFor(from, widget);
  const plugin = source.startsWith("pkg.") && around.packages[source.slice("pkg.".length)];
  return (
    <Dialog
      help="own-widgets/begin"
      title="Save as your own"
      onClose={close}
      foot={
        <>
          <Button onClick={onClose} disabled={isHeld}>
            {isAway ? "Close" : "Cancel"}
          </Button>
          <Button kind="main" disabled={!name || isBusy} onClick={() => void submit()}>
            {isBusy ? "Saving it" : "Save it"}
          </Button>
        </>
      }
    >
      <p>
        {`${was} stays as it is. You get a widget of your own with what you changed.`}
        {card && ` The card on ${card.page} that you came from shows yours then.`}
        {its && fitted(its, widget) !== its && " What it chose for something that you took away goes with that."}
        {plugin && ` It goes on showing the values of ${plugin}, so that has to stay installed.`}
      </p>
      <Field label="Its name">
        <Text
          value={title}
          maxLength={LONGEST}
          onChange={({ target }) => setTitle(target.value)}
          onKeyDown={(event) => event.key === "Enter" && void submit()}
        />
      </Field>
      {isAway && <Note kind="alert">{IS_AWAY}</Note>}
      {why && <Note kind="alert">{why}</Note>}
    </Dialog>
  );
}
