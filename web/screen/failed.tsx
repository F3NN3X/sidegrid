// What was touched here and failed after its touch was answered, such as a long scene: it is said for a while, and then goes by itself.
import { useEffect, useState } from "react";
import type { WireLiveFailed } from "../formats/types";

/** Milliseconds that it is there. */
const STAYS = 8000;

/** `failed`: another object each time something did. */
export function Failed({ failed }: { failed: WireLiveFailed | undefined }) {
  const [over, setOver] = useState<typeof failed>();
  useEffect(() => {
    const timer = setTimeout(() => setOver(failed), STAYS);
    return () => clearTimeout(timer);
  }, [failed]);
  return failed && failed !== over ? <p role="alert">{failed.say}</p> : null;
}
