import { useMemo, useState } from "react";
import { place } from "../../../engine/grid/place.ts";
import type { Card, CardBackdrop, Widget } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { oneCard, wornOn } from "../../draw/one.ts";
import { useRested } from "../../draw/rested.ts";
import { put } from "../../files/fields.ts";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { settled, wrongWith } from "../../pick/picture/address.ts";
import { PictureButton } from "../../pick/picture/button.tsx";
import { PictureDialog } from "../../pick/picture/dialog.tsx";
import { isSeen, Lies } from "../../pick/picture/lies.tsx";
import type { SetCard } from "../card/panel.tsx";
import type { Editing } from "../editing.ts";
import { ofPicture, onBackdrop } from "./changes.ts";
import { Amount } from "./lines.tsx";
import { COVERED, useHardOnCard } from "./readable.ts";

const TAKES = ["value", "program"] as const;

type Set = (change: (back: CardBackdrop) => CardBackdrop, as?: string) => void;

function Lying({ back, set }: { back: CardBackdrop; set: Set }) {
  return (
    <>
      <Amount
        label="Covered"
        unit="%"
        max={100}
        usual={COVERED}
        value={back.dim}
        onValue={(dim) => set((now) => put(now, "dim", dim), "dim")}
      />
      <Amount
        label="Blur"
        unit="px"
        max={60}
        value={back.blur}
        onValue={(blur) => set((now) => put(now, "blur", blur), "blur")}
      />
    </>
  );
}

function Beside({ edit, card, back, set }: { edit: Editing; card: Card; back: CardBackdrop; set: Set }) {
  const { id, screen, page, drawn } = edit;
  const { widgets } = drawn.own;
  const shown = useRested(back);
  const alone = useMemo(() => {
    const box = place(screen, page, screen.size, { widgets }).find((one) => one.card.id === card.id)?.box;
    return oneCard(
      wornOn({ screen, page }),
      onBackdrop(card, () => shown),
      box?.width ?? 1,
      box?.height ?? 1,
    );
  }, [screen, page, widgets, card, shown]);
  return (
    <>
      <Lies
        name={`mine/${id}`}
        screen={alone}
        page="one"
        middle={back.middle}
        seen={shown.middle}
        onMiddle={
          isSeen(back.picture, card.backdrop?.picture) ? (middle) => set((now) => ({ ...now, middle })) : undefined
        }
      />
      <Lying back={back} set={set} />
    </>
  );
}

interface Props {
  edit: Editing;
  card: Card;
  widget: Widget | undefined;
  setCard: SetCard;
}

function Choose({ edit, card, setCard, onClose }: Omit<Props, "widget"> & { onClose: () => void }) {
  const { file, screen } = edit;
  const [draft, setDraft] = useState<CardBackdrop>(card.backdrop ?? {});
  const lies = (now: CardBackdrop, picture: string | undefined) =>
    picture ? ofPicture(now, picture) : put(now, "picture", undefined);
  return (
    <PictureDialog
      title="Behind this card"
      value={card.backdrop?.picture}
      takes={TAKES}
      size={screen.size}
      onUse={(picture, stop) => {
        const made = setCard((now) => onBackdrop(now, () => lies(draft, picture)));
        return settled(picture, made, stop, () => wrongWith(file.state().findings));
      }}
      onClose={onClose}
    >
      {(picture) => (
        <Beside
          edit={edit}
          card={card}
          back={lies(draft, picture)}
          set={(change) => setDraft((now) => change(lies(now, picture)))}
        />
      )}
    </PictureDialog>
  );
}

/** Whether the widget's own settings say how its picture is seen. Then that is the place for it, and here is only what a card has already. */
const saysItself = (widget: Widget | undefined) =>
  [widget?.backdrop ?? []].flat().some(({ dim, blur }) => [dim, blur].some((one) => typeof one === "string"));

/** A picture behind one card: its own, or how much is seen of the one its widget brings. */
export function BehindCard({ edit, card, widget, setCard }: Props) {
  const { backdrop } = card;
  const isOver = saysItself(widget);
  /** The card on which something was changed here: what is under the finger stays, also when nothing is left of it. */
  const [touched, setTouched] = useState<string>();
  const hard = useHardOnCard(edit, card);
  const set: Set = (change, as) => setCard((now) => onBackdrop(now, change), { as: as && `backdrop ${as}` });
  if (isOver && !backdrop && touched !== card.id) return null;
  return (
    <Fold id="card.backdrop" title="Picture behind it" changed={Object.keys(backdrop ?? {}).length}>
      {isOver && (
        <Note>
          <p>What is chosen here goes before Background, under the settings above.</p>
          <Button
            onClick={() => {
              setTouched(undefined);
              set(() => ({}));
            }}
          >
            Use only Background
          </Button>
        </Note>
      )}
      <Line isTall label="Picture">
        <PictureButton
          value={backdrop?.picture}
          none={widget?.backdrop ? "The widget's own" : "None"}
          opens={(close) => <Choose {...{ edit, card, setCard }} onClose={close} />}
        />
      </Line>
      {backdrop?.picture && (
        <Button
          onClick={() =>
            setCard((now) =>
              onBackdrop(now, (back) =>
                widget?.backdrop ? put(put(back, "picture", undefined), "middle", undefined) : {},
              ),
            )
          }
        >
          Take it away
        </Button>
      )}
      {(backdrop?.picture || widget?.backdrop) && (
        <Lying
          back={backdrop ?? {}}
          set={(change, as) => {
            setTouched(card.id);
            set(change, as);
          }}
        />
      )}
      {hard && (
        <Note>
          <p>{hard}</p>
        </Note>
      )}
    </Fold>
  );
}
