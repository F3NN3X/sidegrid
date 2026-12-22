import { useMemo, useState } from "react";
import type { Screen, ScreenBackground } from "../../../formats/types.ts";
import { useRested } from "../../draw/rested.ts";
import { settled, wrongWith } from "../../pick/picture/address.ts";
import { PictureDialog } from "../../pick/picture/dialog.tsx";
import { isSeen, Lies } from "../../pick/picture/lies.tsx";
import type { Editing } from "../editing.ts";
import { ofPicture, onBack, type Where, withPicture } from "./changes.ts";
import { Lying, type SetBack } from "./lines.tsx";

const NONE: ScreenBackground = {};
const TAKES = ["video", "value"] as const;

interface BesideProps {
  edit: Editing;
  /** The picture there is now. */
  was: string | undefined;
  /** As it would be. */
  back: ScreenBackground;
  set: SetBack;
}

/** The page over the picture, and how that lies. */
function Beside({ edit: { id, screen, page }, was, back, set }: BesideProps) {
  const shown = useRested(back);
  const drawn = useMemo((): Screen => ({ ...screen, pages: [{ ...page, background: shown }] }), [screen, page, shown]);
  return (
    <>
      <Lies
        name={`mine/${id}`}
        screen={drawn}
        page={page.id}
        middle={back.middle}
        seen={shown.middle}
        onMiddle={
          back.picture && back.fit !== "contain" && isSeen(back.picture, was)
            ? (middle) => set((now) => ({ ...now, middle }))
            : undefined
        }
      />
      <Lying back={back} set={set} />
    </>
  );
}

/** Chooses the picture or the video behind this page, or behind all of them. It is there only once somebody says so. */
export function ChooseBack({
  edit,
  where,
  back = NONE,
  onClose,
}: {
  edit: Editing;
  where: Where;
  back: ScreenBackground | undefined;
  onClose: () => void;
}) {
  const { file, screen, page } = edit;
  /** What was tried out here, one after the other: it is done again on what the file has by then. */
  const [draft, setDraft] = useState<ScreenBackground>(() => {
    const { picture, fit, dim, blur, middle } = back;
    return { picture, fit, dim, blur, middle };
  });
  const lies = (now: ScreenBackground, picture: string | undefined) => (picture ? ofPicture(now, picture) : now);
  const over = (now: ScreenBackground, picture: string | undefined): ScreenBackground => {
    const { fit, dim, blur, middle } = lies(draft, picture);
    const next = picture ? withPicture(now, picture) : now;
    const all = Object.entries({ ...next, fit, dim, blur, middle }).filter(([, value]) => value !== undefined);
    return Object.fromEntries(all);
  };
  return (
    <PictureDialog
      title={where === "page" ? `Behind ${page.title}` : "Behind all pages"}
      value={back.picture}
      takes={TAKES}
      size={screen.size}
      onUse={(picture, stop) => {
        const made = file.change(onBack(where, page.id, (now) => over(now, picture)));
        return settled(picture, made, stop, () => wrongWith(file.state().findings));
      }}
      onClose={onClose}
    >
      {(picture) => (
        <Beside
          edit={edit}
          was={back.picture}
          back={over(back, picture)}
          set={(change) => setDraft((now) => change(lies(now, picture)))}
        />
      )}
    </PictureDialog>
  );
}
