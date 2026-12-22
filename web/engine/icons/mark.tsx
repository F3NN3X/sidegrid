// The icon of a page, a key or a rule: one by its name, a picture, or a few letters.
import { memo, useMemo } from "react";
import type { AnyIcon } from "../../formats/types";
import { shows } from "../elements/image/image";
import type { Scope } from "../scope";
import { valueIn } from "../theme/pictures";
import { mark } from "../write";
import { Icon } from "./icon";

/** Until its picture is there, and when there is none, the first letters of its name stand there. */
function Picture({ name, letters, scope }: { name: string; letters: string; scope: Scope }) {
  const ref = useMemo(
    () => (node: HTMLSpanElement | null) => {
      if (!node) return undefined;
      const picture = node.querySelector("img") as HTMLImageElement;
      const shown = shows(picture, scope.source, (isThere) => mark(node, "data-there", isThere ? "" : undefined));
      const inside = valueIn(name);
      const read = inside === undefined ? undefined : scope.raw(inside);
      const stop = scope.add((look) => {
        const now = read ? read(look).value : name;
        shown.show(typeof now === "string" ? now : undefined);
      });
      return () => {
        stop();
        shown.end();
      };
    },
    [name, scope],
  );
  return (
    <span className="sign" ref={ref}>
      <img alt="" draggable={false} />
      <Letters>{letters}</Letters>
    </span>
  );
}

const Letters = ({ children }: { children: string }) => (
  <span className="letters" data-part="icon">
    {children}
  </span>
);

const initials = (name: string) =>
  name
    .split(/\s+/)
    .slice(0, 2)
    .map((word) => [...word][0] ?? "")
    .join("")
    .toUpperCase();

/** `name` is what it stands for: its first letters are there when it has no icon. */
export const Mark = memo(function Mark({ icon, name, scope }: { icon?: AnyIcon; name: string; scope: Scope }) {
  if (icon === undefined) return <Letters>{initials(name)}</Letters>;
  if (typeof icon !== "string") return <Letters>{icon.letters}</Letters>;
  // A picture has a dot, a slash or a value in its name, and an icon never has.
  if (/[./{]/.test(icon)) return <Picture name={icon} letters={initials(name)} scope={scope} />;
  return <Icon name={icon} scope={scope} />;
});
