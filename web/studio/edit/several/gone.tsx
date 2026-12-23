import { whyGone } from "../../../engine/missing.ts";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { isEditor } from "../../editor.ts";
import { toPackage } from "../../frame/open/to-package.ts";
import type { Editing } from "../editing.ts";

/** What a widget that can't be shown now needs. Undefined: no package brings it, or it is there. */
export function packageOf(
  { drawn }: Pick<Editing, "drawn">,
  widget: string,
): { id: string; isMissing: boolean } | undefined {
  const [id = ""] = widget.split("/");
  if (!id.includes(".") || !drawn.own.gone.includes(widget)) return undefined;
  return { id, isMissing: drawn.own.lacks?.[id] === "missing" };
}

/** Why a card has no widget now, that nothing of it is lost, and the way to get it back. */
export function Gone({ edit, widget }: { edit: Editing; widget: string }) {
  const needs = packageOf(edit, widget);
  return (
    <Note kind="alert">
      <p>
        {needs?.isMissing
          ? `The widget ${widget} is from the package ${needs.id}, which isn't installed.`
          : (whyGone(widget, edit.drawn.own) ?? `The widget ${widget} can't be read now.`)}
      </p>
      <p>The card keeps its place and all that was chosen for it, and is as before when the widget is back.</p>
      {needs && !isEditor && (
        <Button onClick={() => toPackage(needs)}>
          {needs.isMissing ? "Install it in the Marketplace" : "Look in the Marketplace"}
        </Button>
      )}
    </Note>
  );
}
