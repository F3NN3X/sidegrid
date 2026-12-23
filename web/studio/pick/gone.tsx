import { Button } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { useAround } from "../draw/around.ts";
import { isEditor } from "../editor.ts";
import { toPackage } from "../frame/open/to-package.ts";

/** The package that brings this command or value, when it can't be used now. */
function useGone(name: string): { id: string; isMissing: boolean } | undefined {
  const around = useAround();
  const [, id] = /^pkg\.([^.]+\.[^.]+)\./.exec(name) ?? [];
  // Another PC isn't told which packages there are.
  if (!around || !id || isEditor) return undefined;
  const isMissing = !Object.hasOwn(around.packages, id) || around.lacks[id] === "missing";
  return isMissing || around.lacks[id] ? { id, isMissing } : undefined;
}

/** The way to the package of a command or a value that is gone. */
export function ToPackage({ name }: { name: string }) {
  const gone = useGone(name);
  if (!gone) return null;
  return (
    <Button onClick={() => toPackage(gone)}>
      {gone.isMissing ? "Install it in the Marketplace" : "Look in the Marketplace"}
    </Button>
  );
}

/** Says of a value that its package is gone, and that what was chosen stays. */
export function GoneValue({ name }: { name: string }) {
  const gone = useGone(name);
  if (!gone) return null;
  return (
    <Note>
      <p>
        {gone.isMissing
          ? `This value is from the package ${gone.id}, which isn't installed. What is asked of it is kept.`
          : `This value is from the package ${gone.id}, which can't be used now. What is asked of it is kept.`}
      </p>
      <ToPackage name={name} />
    </Note>
  );
}
