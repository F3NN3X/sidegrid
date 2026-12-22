import type { Button } from "../../../formats/types";
import { both, useTouched } from "../../actions/use";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common } from "../common";
import { Line } from "../text/text";

/** A key for touch. */
export function ButtonElement({ spec, scope }: { spec: Button; scope: Scope }) {
  const touched = useTouched(spec, scope, spec.button);
  const start = (node: HTMLButtonElement) => {
    const readState = scope.states(spec.state);
    // Without words a screen reader has the name of its icon.
    const name = !spec.button && spec.icon ? scope.text(spec.icon) : undefined;
    return (look: Look) => {
      const now = readState(look);
      mark(node, "data-state", states(...now, spec.button ? undefined : "icon"));
      mark(node, "aria-pressed", now.includes("on") ? "true" : now.includes("off") ? "false" : undefined);
      if (name) mark(node, "aria-label", name(look).text);
      scope.means(node, ...now);
    };
  };
  return (
    <button
      type="button"
      className="button"
      data-part="button"
      {...common(spec)}
      data-size={spec.size ?? "M"}
      ref={both(scope.write(start), touched?.ref)}
    >
      {spec.icon && <Icon name={spec.icon} scope={scope} />}
      {spec.button && <Line part="text" template={spec.button} scope={scope} />}
    </button>
  );
}
