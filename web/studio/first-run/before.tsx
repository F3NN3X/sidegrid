import { Note } from "../../ui/note.tsx";
import type { Earlier } from "../frame/first-start.ts";

/** Where the last 1.x can be had. It opens what its folder has. */
const LAST = "https://github.com/F3NN3X/sidegrid/releases/tag/v1.4.0-beta.9";

/** What became of the 1.x that is on this PC, and how to go back to it. */
export function Before({ earlier: { title, folder, program, instead } }: { earlier: Earlier }) {
  const last = (
    <a href={LAST} target="_blank" rel="noreferrer">
      Sidegrid 1.4
    </a>
  );
  const back = () => {
    if (program) return "To go back to it, open it from the Start menu: it is still installed.";
    if (!instead) return <>To go back to it, install {last}: it opens what is in that folder.</>;
    return (
      <>
        This Sidegrid came in the place of its program. To go back, uninstall this one first, in Windows under Settings
        › Apps, and then install {last}: it opens what is in that folder.
      </>
    );
  };
  return (
    <Note>
      <p>
        <b>What you made in {title} was left alone.</b> This is a new Sidegrid, and it doesn't open that. It is still in{" "}
        <code>{folder}</code>
      </p>
      <p>
        Its lines in the settings of Claude Code and Codex stay too. Sidegrid can take those over, but only when you ask
        for it, in Data sources under Coding agents.
      </p>
      <p>{back()}</p>
    </Note>
  );
}
