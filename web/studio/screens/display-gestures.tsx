// What several fingers do on a whole display, whichever page it shows.
import type { Display, Displays, Screen } from "../../formats/types.ts";
import { Note } from "../../ui/note.tsx";
import { type AsDisplay, useDrawn } from "../draw/drawn.ts";
import type { Doc } from "../files/document.ts";
import { type FormAround, FormProvider } from "../form/around.tsx";
import { Fold } from "../form/fold.tsx";
import { Line } from "../form/line.tsx";
import { ActionChooser } from "../pick/action/action.tsx";
import { type Way, waysOf, withWay } from "./changes.ts";

const NOTHING = "Nothing.";
const WAYS: readonly { way: Way; label: string; none?: string }[] = [
  { way: ["two", "up"], label: "Two fingers swipe up" },
  { way: ["two", "down"], label: "Two fingers swipe down" },
  {
    way: ["three", "tap"],
    label: "Three fingers tap",
    none: "Shows at the bottom how touches are read, and hides it again.",
  },
  { way: ["three", "left"], label: "Three fingers swipe to the left" },
  { way: ["three", "right"], label: "Three fingers swipe to the right" },
  { way: ["three", "up"], label: "Three fingers swipe up" },
  { way: ["three", "down"], label: "Three fingers swipe down" },
];

/** They are on no card, and on no screen of their own. */
const NO_CARD = { id: "" };
const USUAL: AsDisplay = {};
const BARE: Screen = {
  format: 1,
  title: "A screen",
  size: { width: 1280, height: 720 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "Page", cards: [] }],
};

interface Props {
  own: Display;
  file: Doc<Displays>;
  /** The pages of the screen it shows. */
  pages: FormAround["pages"];
}

function Ways({ own, file, pages }: Props) {
  const { id, press, gestures } = own;
  const drawn = useDrawn(BARE, USUAL);
  if (!drawn) return null;
  const all = waysOf(gestures);
  return (
    <FormProvider card={NO_CARD} widget={undefined} drawn={drawn} pages={pages}>
      <Note>
        <p>
          What lies under the fingers isn't pressed. On a list they scroll it instead, and two on a slider move that.
        </p>
        <p>
          Two fingers to the left or right turn the page, as before. Where Windows handles the touch, it can keep three
          fingers for itself until you turn that off in Windows, under Bluetooth & devices › Touch.
        </p>
      </Note>
      {WAYS.map(({ way, label, none = NOTHING }) => (
        <Line key={label} isTall label={label}>
          <ActionChooser
            label={label}
            value={all[way.join(" ")]}
            none={none}
            onChange={(change, how) =>
              file.change(withWay(id, way, change), {
                ...how,
                as: how?.as && `${id} gestures ${way.join(" ")} ${how.as}`,
              })
            }
          />
        </Line>
      ))}
      {!press && JSON.stringify(gestures ?? {}).includes('"deck.press"') && (
        <Note>
          <p>This display may not press Stream Deck keys yet. Turn that on under What a touch on it may do.</p>
        </Note>
      )}
    </FormProvider>
  );
}

export function GesturesOf(props: Props) {
  return (
    <Fold
      id="display.gestures"
      title="What several fingers do"
      help="displays/several-fingers"
      changed={Object.keys(waysOf(props.own.gestures)).length}
    >
      <Ways {...props} />
    </Fold>
  );
}
