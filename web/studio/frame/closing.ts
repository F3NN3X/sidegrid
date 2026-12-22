import { useEffect } from "react";
import { closing } from "./app.ts";
import { leave } from "./unsaved.tsx";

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
