import { useEffect } from "react";
import { closing } from "./app.ts";
import { say } from "./messages.tsx";
import { isUnsaved, leave } from "./unsaved.tsx";

// Before an update the app asks each window whether something would be lost. With `leads` this is the one where it is, and in front now.
window.addEventListener("sidegrid-unsaved", (event) => {
  if ((event as CustomEvent<{ leads: boolean } | null>).detail?.leads)
    say("This isn't saved yet. Save it or take it back, and Sidegrid can be updated.");
  else closing(isUnsaved() ? "unsaved" : "saved");
});

/**
 * The app holds a window that is to close, and asks its page (desktop/src/closing.rs): what is typed is asked about first, and what waits
 * is saved. The app closes it after three seconds of that, saved or not. The browser keeps what wasn't, but not of the displays and the
 * settings (files/files.ts).
 */
export function useClosing(save?: () => Promise<unknown>) {
  useEffect(() => {
    const onClosing = (event: Event) => {
      let isGoing = false;
      const go = async () => {
        isGoing = true;
        closing("saves");
        // A name that is being typed is taken when its field is left.
        if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
        await save?.();
        closing("done");
      };
      if (!(event as CustomEvent<{ asks: boolean }>).detail.asks) return void go();
      leave(go);
      if (!isGoing) closing("asks");
    };
    window.addEventListener("sidegrid-closing", onClosing);
    return () => window.removeEventListener("sidegrid-closing", onClosing);
  }, [save]);
}
