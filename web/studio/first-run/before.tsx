import { Note } from "../../ui/note.tsx";
import type { Earlier } from "../frame/first-start.ts";

/** Where its last version can be had. It opens what its folder has. */
const LAST = "https://github.com/F3NN3X/sidegrid/releases/tag/v1.4.0-beta.9";

/** What became of the InfoPanel Studio that is on this PC, and how to go back to it. */
export function Before({ earlier: { folder, program, instead } }: { earlier: Earlier }) {
  const last = (
    <a href={LAST} target="_blank" rel="noreferrer">
      InfoPanel Studio 1.4
    </a>
  );
  const back = () => {
    if (program) return "InfoPanel Studio is still installed. Open it from the Start menu.";
    if (!instead) return <>To go back to it, install {last}: it opens what is in that folder.</>;
    return (
      <>
        Sidegrid replaced the previous app. To reopen those files, uninstall Sidegrid in Windows Settings › Apps, then
        reinstall {last}.
      </>
    );
  };
  return (
    <Note>
      <p>
        <b>Your InfoPanel Studio files haven't changed.</b> Version 1.4 also used the name Sidegrid. This app cannot
        open those files. You can find them in <code>{folder}</code>.
      </p>
      <p>Claude Code and Codex still use the previous settings. To switch, open Data sources › Coding agents.</p>
      <p>{back()}</p>
    </Note>
  );
}
