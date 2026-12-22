// For a dialog that has the server make something: it can be closed only when that is over, or when nobody knows how long it takes.
import { useEffect, useRef, useState } from "react";

/** Names of copies that are on their way: the dialog can be closed and opened again meanwhile. */
export const onTheirWay = new Set<string>();

export const IS_AWAY =
  "Sidegrid doesn't answer. You can close this: when it answers again, you are told whether the copy is made.";

export function useOnItsWay() {
  const [isBusy, setBusy] = useState(false);
  const [isAway, setAway] = useState(false);
  /** Whether it is still open: another section can be, when the answer comes. */
  const isOpen = useRef(true);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);
  return {
    isBusy,
    isAway,
    /** Not while the copy is on its way: it would be made all the same. But nobody has to wait for a server that is away. */
    isHeld: isBusy && !isAway,
    isOpen,
    begin: () => setBusy(true),
    onAway: () => setAway(true),
    end() {
      setBusy(false);
      setAway(false);
    },
  };
}
