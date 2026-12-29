import { useEffect, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { isLoginOff, openStartupApps } from "../frame/app.ts";

/** Said under Start with Windows when that is on here and off in Windows. Only the user changes it there. */
export function OffInWindows({ value }: { value: unknown }) {
  const isOn = value === true;
  const [isOff, setOff] = useState(false);
  useEffect(() => {
    if (!isOn) return;
    const look = () => void isLoginOff().then(setOff, () => setOff(false));
    look();
    // They come back from Windows' own window.
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [isOn]);
  if (!isOn || !isOff) return null;
  return (
    <Note kind="status">
      <p>Sidegrid is turned off in Windows Startup apps, so it doesn't start with Windows. Turn it on there.</p>
      <Button onClick={openStartupApps}>Open Startup apps</Button>
    </Note>
  );
}
