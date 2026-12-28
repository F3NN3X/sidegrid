import type { Severity } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";

const WORDS: Record<string, string> = { info: "Info", warning: "Warning", danger: "Danger" };
/** How serious it is, for who can't see the sign. */
export const wordOf = (severity: Severity | undefined) => WORDS[severity ?? ""] ?? "";

/**
 * How serious something is, as a shape and in its colour. With the icon of what it is about that is the sign, and how serious it is
 * stands beside it as a small shape: a colour alone says nothing to some.
 */
export const Sign = ({ of, icon, scope }: { of?: Severity; icon?: string; scope: Scope }) => (
  <span
    className="serious"
    data-role={of}
    data-about={icon ? "" : undefined}
    {...(of && { role: "img", "aria-label": wordOf(of) })}
  >
    <Icon name={icon ?? (of === "info" ? "bell" : "alert")} scope={scope} />
  </span>
);
