import { type CSSProperties, useMemo } from "react";
import type { AnyIcon, Heading } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";
import { slotted } from "../../scripts/slots";
import { valueIn } from "../../theme/pictures";
import { mark } from "../../write";
import { common } from "../common";
import { shows } from "../image/image";
import { Line } from "../text/text";

/** A picture where an icon stands. Its name can follow a value. */
function Picture({ name, scope }: { name: string; scope: Scope }) {
  const ref = useMemo(
    () => (node: HTMLImageElement | null) => {
      if (!node) return undefined;
      const shown = shows(node, scope.source, (isThere) => mark(node, "data-empty", isThere ? undefined : ""));
      const inside = valueIn(name);
      const read = inside === undefined ? undefined : scope.raw(inside);
      const stop = scope.add((look) => shown.show(read ? textOf(read(look).value) : name));
      return () => {
        stop();
        shown.end();
      };
    },
    [name, scope],
  );
  return <img className="mark" alt="" data-empty="" ref={ref} />;
}
const textOf = (value: unknown) => (typeof value === "string" ? value : undefined);

/** An icon by its name, or a few letters. */
function Mark({ icon, scope }: { icon: AnyIcon; scope: Scope }) {
  if (typeof icon === "string") return <Icon name={icon} scope={scope} />;
  return (
    <span className="letters" data-part="icon">
      {icon.letters}
    </span>
  );
}
/** A picture has a dot, a slash or a value in its name, and an icon that a card has never has. */
const isPicture = (icon: AnyIcon | undefined): icon is string => typeof icon === "string" && /[./{]/.test(icon);

/** A note that is one value alone can be a name, and its letters are a little wider than as many digits: by so much in all, in digits. */
const NAME = 0.25;
/** How many digits wide the room is that a value in a note is given, how many there are of a list, and all that a script says. */
const [VALUE, COUNT, SAID] = [8, 3, 12];
/**
 * It goes before anything a widget says may go, so that the title is whole. What it says can be another any moment, so whether it has room
 * is told from a room that stays the same: see the sheet. What is longer than what the title leaves is cut.
 */
const noteOf = (note: string) => {
  const filled = note.replace(/\{[^}]*\}/g, (value) => "0".repeat(value.endsWith(":count}") ? COUNT : VALUE));
  const wide = slotted(note) === undefined ? filled.length + (/^\{(?!set\.)[^{}]+\}$/.test(note) ? NAME : 0) : SAID;
  return { "data-drop": 21, style: { "--room": `${wide}ch` } as CSSProperties };
};

export function HeadingElement({ spec, scope }: { spec: Heading; scope: Scope }) {
  // What a card says itself goes in place of what its widget has there.
  const card = spec === scope.heading ? scope.card : undefined;
  // Until its picture is there, the widget's own icon is.
  const picture = isPicture(card?.icon) ? card.icon : undefined;
  const icon = picture === undefined ? (card?.icon ?? spec.icon) : spec.icon;
  const title = card?.title ?? spec.heading;
  return (
    <div className="heading" data-part="heading" {...common(spec)}>
      {picture !== undefined && <Picture name={picture} scope={scope} />}
      {icon && <Mark icon={icon} scope={scope} />}
      {title && <span data-part="index" />}
      {title && <Line part="title" template={title} state={spec.state} scope={scope} />}
      {title && <span data-part="rule" />}
      {spec.note && <Line part="note" template={spec.note} isExtra scope={scope} rest={noteOf(spec.note)} />}
    </div>
  );
}
