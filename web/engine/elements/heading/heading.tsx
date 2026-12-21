import type { AnyIcon, Heading } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";
import { common } from "../common";
import { Line } from "../text/text";

/** An icon by its name, or a few letters. */
function Mark({ icon, scope }: { icon: AnyIcon; scope: Scope }) {
  if (typeof icon === "string") return <Icon name={icon} scope={scope} />;
  return (
    <span className="letters" data-part="icon">
      {icon.letters}
    </span>
  );
}
/** A picture has a dot, a slash or a value in its name, and an icon never has. Pictures come later: until then it is the widget's own. */
const isPicture = (icon: AnyIcon | undefined) => typeof icon === "string" && /[./{]/.test(icon);

export function HeadingElement({ spec, scope }: { spec: Heading; scope: Scope }) {
  // What a card says itself goes in place of what its widget has there.
  const card = spec === scope.heading ? scope.card : undefined;
  const icon = isPicture(card?.icon) ? spec.icon : (card?.icon ?? spec.icon);
  const title = card?.title ?? spec.heading;
  return (
    <div className="heading" data-part="heading" {...common(spec)}>
      {icon && <Mark icon={icon} scope={scope} />}
      {title && <Line part="title" template={title} state={spec.state} scope={scope} />}
      {spec.note && <Line part="note" template={spec.note} isExtra scope={scope} />}
    </div>
  );
}
