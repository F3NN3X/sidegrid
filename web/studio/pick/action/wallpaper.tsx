import { isEditor } from "../../editor.ts";
import { Line } from "../../form/line.tsx";
import { DesktopOff } from "../monitors/off.tsx";
import { PictureButton } from "../picture/button.tsx";
import { PictureDialog } from "../picture/dialog.tsx";

/** A picture that is added is made as large as this: a usual large monitor. */
const SIZE = { width: 3840, height: 2160 };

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
      {!isEditor && <DesktopOff what="Changing the wallpaper" />}
    </>
  );
}
