import type { Severity } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";

/** How serious something is, as a shape and in its colour. */
export const Sign = ({ of, scope }: { of?: Severity; scope: Scope }) => (
  <span className="serious" data-role={of}>
    <Icon name={of === "info" ? "bell" : "alert"} scope={scope} />
  </span>
);
