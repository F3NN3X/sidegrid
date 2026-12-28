// For a dialog that has the server make something: it can be closed only when that is over, or when nobody knows how long it takes.
import { useEffect, useRef, useState } from "react";

/** Names of copies and new screens that are on their way: the dialog can be closed and opened again meanwhile. */
export const onTheirWay = new Set<string>();

export const awayWith = (what: string) =>
  `Sidegrid isn't responding. You can close this window. We'll confirm whether ${what} was created when Sidegrid reconnects.`;
export const IS_AWAY = awayWith("the copy");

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
