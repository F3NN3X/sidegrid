import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { isEditor } from "../../editor.ts";
import { useFile } from "../../files/use.ts";
import { Line } from "../../form/line.tsx";
import { PictureButton } from "../picture/button.tsx";
import { PictureDialog } from "../picture/dialog.tsx";

/** A picture that is added is made as large as this: a usual large monitor. */
const SIZE = { width: 3840, height: 2160 };

/** That it does nothing yet, with what mends it. Another PC isn't told how this one is set. */
function Off() {
  const { file, doc } = useFile("settings");
  if (!doc || doc.safety?.desktop) return null;
  return (
    <Note>
      <p>Changing the wallpaper is off. Enable it in Settings › Safety.</p>
      <Button onClick={() => file.change((all) => ({ ...all, safety: { ...all.safety, desktop: true } }))}>
        Let scenes change it
      </Button>
    </Note>
  );
}

/** The picture of the library that a scene has Windows show. */
export function WallpaperLine({ value, onValue }: { value: string; onValue: (picture: string) => void }) {
  return (
    <>
      <Line isWide label="Picture" hint={value ? undefined : "Required for this action."}>
        <PictureButton
          value={value || undefined}
          opens={(close) => (
            <PictureDialog
              title="Wallpaper"
              value={value || undefined}
              takes={[]}
              size={SIZE}
              onUse={async (picture) => {
                if (!picture.startsWith("mine/")) return "Add the picture to Library first, then choose it there.";
                onValue(picture);
                return undefined;
              }}
              onClose={close}
            />
          )}
        />
      </Line>
      {!isEditor && <Off />}
    </>
  );
}
