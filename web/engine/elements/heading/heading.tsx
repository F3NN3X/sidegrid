import type { Heading } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";
import { common } from "../common";
import { Line } from "../text/text";

export function HeadingElement({ spec, scope }: { spec: Heading; scope: Scope }) {
  return (
    <div className="heading" data-part="heading" {...common(spec)}>
      {spec.icon && <Icon name={spec.icon} scope={scope} />}
      <Line part="title" template={spec.heading} state={spec.state} scope={scope} />
      {spec.note && <Line part="note" template={spec.note} isExtra scope={scope} />}
    </div>
  );
}
