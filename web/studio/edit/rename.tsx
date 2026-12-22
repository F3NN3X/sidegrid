import { useRef } from "react";
import { Text } from "../../ui/field.tsx";

interface Props {
  /** What it is the name of. */
  label: string;
  title: string;
  longest: number;
  className?: string;
  /** Another name than before, and not an empty one. */
  onName: (title: string) => void;
  /** `byKey`: the keyboard ended it, so the focus goes back to what has the name. */
  onEnd: (byKey: boolean) => void;
}

/** A name as a field, in the place where it stands. Enter or a press elsewhere takes it, and Escape leaves it as it was. */
export function Rename({ label, title, longest, className, onName, onEnd }: Props) {
  const isOver = useRef(false);
  const end = (typed?: string, byKey = false) => {
    if (isOver.current) return;
    isOver.current = true;
    const next = typed?.trim();
    if (next && next !== title) onName(next);
    onEnd(byKey);
  };
  return (
    <Text
      aria-label={label}
      className={className}
      defaultValue={title}
      maxLength={longest}
      ref={(field) => {
        field?.focus();
        field?.select();
      }}
      onBlur={(event) => end(event.target.value)}
      onKeyDown={(event) => {
        if (event.key !== "Enter" && event.key !== "Escape") return;
        // The focus goes on in the middle of this, and what gets it would be pressed by the same key.
        event.preventDefault();
        end(event.key === "Enter" ? event.currentTarget.value : undefined, true);
      }}
    />
  );
}
