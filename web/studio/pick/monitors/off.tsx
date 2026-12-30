import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { useFile } from "../../files/use.ts";

/** That neither the monitors nor the wallpaper are changed yet, with what mends it. */
export function DesktopOff({ what }: { what: string }) {
  const { file, doc } = useFile("settings");
  if (!doc || doc.safety?.desktop) return null;
  return (
    <Note>
      <p>{what} is off. Enable it in Settings › Safety.</p>
      <Button onClick={() => file.change((all) => ({ ...all, safety: { ...all.safety, desktop: true } }))}>
        Let scenes change monitors and wallpaper
      </Button>
    </Note>
  );
}
