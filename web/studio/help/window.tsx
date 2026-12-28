import { useEffect } from "react";
import { Button } from "../../ui/button.tsx";
import { Beside } from "../frame/beside.tsx";
import { putBack } from "./open.ts";
import { Articles } from "./panel.tsx";
import { show, useSteps } from "./steps.ts";

const asked = () => decodeURIComponent(location.hash.slice(1));
show(asked());

/** Help in a window of its own. What it is to show is in its address, and F1 in another window changes that. */
export function HelpWindow() {
  const { to } = useSteps();
  // Where the user went in it is its address too, for when it opens again.
  useEffect(() => history.replaceState(null, "", `#${to}`), [to]);
  useEffect(() => {
    // Also of the one that is shown: from its beginning, and in place of what is searched for.
    const hear = () => show(asked());
    window.addEventListener("hashchange", hear);
    return () => window.removeEventListener("hashchange", hear);
  }, []);
  return (
    <Beside title="Help">
      <Articles tools={<Button kind="bare" icon="dock" tip="Dock Help beside Studio" onClick={putBack} />} />
    </Beside>
  );
}
