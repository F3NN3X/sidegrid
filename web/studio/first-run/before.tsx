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
    if (program) return "To go back to it, open it from the Start menu: it is still installed.";
    if (!instead) return <>To go back to it, install {last}: it opens what is in that folder.</>;
    return (
      <>
        Sidegrid came in the place of its program. To go back, uninstall Sidegrid first, in Windows under Settings ›
        Apps, and then install {last}: it opens what is in that folder.
      </>
    );
  };
  return (
    <Note>
      <p>
        <b>What you made in InfoPanel Studio was left alone.</b> Its last version, 1.4, was already called Sidegrid, but
        this is another program, and it doesn't open that. It is still in <code>{folder}</code>
      </p>
      <p>
        Its lines in the settings of Claude Code and Codex stay too. Sidegrid can take those over, but only when you ask
        for it, in Data sources under Coding agents.
      </p>
      <p>{back()}</p>
    </Note>
  );
}
