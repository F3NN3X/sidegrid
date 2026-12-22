// A widget somebody gave is the user's own as soon as it is opened, as one they made. It never takes the place of another one.
import { useEffect, useRef, useState } from "react";
import type { WireOffer } from "../../../formats/types.ts";
import { Note } from "../../../ui/note.tsx";
import { useAround } from "../../draw/around.ts";
import { makeOwn } from "../../files/own.ts";
import { ask } from "../../server.ts";
import { go } from "../address.ts";
import { say } from "../messages.tsx";

interface Props {
  /** What it came in, which is installed by now. */
  offer: WireOffer;
  /** Such as `shared.gauge-1a2b3c4d/widget-1`. */
  name: string;
  title: string;
  /** It is theirs now, and Widgets is open with it. */
  onDone: () => void;
}

export function UseWidget({ offer, name, title, onDone }: Props) {
  const around = useAround();
  const [why, setWhy] = useState<string>();
  const hasBegun = useRef(false);
  useEffect(() => {
    if (!around || hasBegun.current) return;
    hasBegun.current = true;
    const make = async () => {
      const made = await makeOwn(name, title, around);
      if ("why" in made) return setWhy(made.why);
      // Otherwise it is listed twice. One that was here before can be on a page.
      if (!offer.before) await ask(`/api/packages/${offer.id}`, { method: "DELETE" }).catch(() => {});
      say(`${title} is one of your own widgets now.`);
      onDone();
      go("widgets", "open", made.name);
    };
    void make();
  }, [around, offer, name, title, onDone]);
  if (!why) return <p>One moment</p>;
  return (
    <Note kind="alert">
      <p>{`It isn't among your own widgets: ${why} It is with those of packages, and you can make your own from it there.`}</p>
    </Note>
  );
}
