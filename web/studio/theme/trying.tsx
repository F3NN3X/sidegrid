import { Button } from "../../ui/button.tsx";
import { Tick } from "../../ui/switch.tsx";
import styles from "./trying.module.css";

interface Props {
  title: string;
  where: "screen" | "page";
  /** Whether the user's own background stays. Undefined: there is none that would hide the theme's. */
  keepsBack: boolean | undefined;
  onBack: (keeps: boolean) => void;
  /** Undefined: there is nothing to keep, as the theme is gone. */
  onKeep: (() => void) | undefined;
  onLeave: () => void;
}

/** Stands over the page as long as a theme is only tried. */
export function Trying({ title, where, keepsBack, onBack, onKeep, onLeave }: Props) {
  return (
    <section className={styles.trying} aria-label="Theme preview">
      <p>
        <b>{`Previewing ${title}`}</b>
        <small>{`On ${where === "screen" ? "the whole screen" : "this page"}. Your displays don't show it yet.`}</small>
      </p>
      {keepsBack !== undefined && (
        <Tick checked={keepsBack} onChange={({ target }) => onBack(target.checked)}>
          Keep my background
        </Tick>
      )}
      <span>
        <Button onClick={onLeave}>Go back</Button>
        <Button kind="main" disabled={!onKeep} onClick={onKeep}>
          Apply theme
        </Button>
      </span>
    </section>
  );
}
