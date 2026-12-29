// What of a screen or a theme goes to everybody only when its author says yes to it. None of it is ticked to begin with.
import { useState } from "react";
import type { WireLookAtSend, WireSendChoice } from "../../../../formats/types.ts";
import { Text } from "../../../../ui/field.tsx";
import { Tick } from "../../../../ui/switch.tsx";
import { useBytes } from "../../../draw/bytes.ts";
import { ask } from "../../../server.ts";
import styles from "./send.module.css";

/** By the id of what goes: who made it, when somebody else did. */
export type Chosen = Readonly<Record<string, string>>;

export const NOTHING: Chosen = {};

/** As the server is asked. */
export const asAsked = (chosen: Chosen): NonNullable<WireLookAtSend["chosen"]> =>
  Object.entries(chosen).map(([id, by]) => (by.trim() ? { id, by: by.trim() } : { id }));

/** Whether what is ticked is what was looked at. `seen`: as it was asked for then. */
export const isAsSeen = (chosen: Chosen, seen: Chosen) =>
  JSON.stringify(asAsked(chosen).sort(byId)) === JSON.stringify(asAsked(seen).sort(byId));

const byId = (a: { id: string }, b: { id: string }) => (a.id < b.id ? -1 : 1);

type Kind = WireSendChoice["kind"];
const isMedia = ({ kind }: WireSendChoice) => kind === "picture" || kind === "video";
const GROUPS: { title: string; about: string; kinds: readonly Kind[] }[] = [
  {
    title: "Pictures and videos",
    about: "Tick one only if you made it or may share it. Without it, its place is empty or shows the theme's own.",
    kinds: ["picture", "video"],
  },
  {
    title: "Web pages and pictures from the internet",
    about: "Everybody would see the address. Tick one only if it is a page that anybody may open.",
    kinds: ["web"],
  },
  {
    title: "Touches that do something on the PC",
    about:
      "They would do it with exactly what is said here, on the PC of whoever uses your screen. Its page on Themely says so.",
    kinds: ["touch"],
  },
  { title: "Alerts", about: "They come up on the displays of whoever uses your screen.", kinds: ["alert"] },
];

interface Props {
  choices: readonly WireSendChoice[];
  chosen: Chosen;
  onChoose: (chosen: Chosen) => void;
}

/** The name of a file can have any letter in it. */
const pathOf = (from: string) => from.split("/").map(encodeURIComponent).join("/");

function Media({ of: { kind, say, from } }: { of: WireSendChoice }) {
  const [isBroken, setBroken] = useState(false);
  const read = async (signal: AbortSignal) => {
    const answer = await ask(pathOf(from ?? ""), { signal });
    return answer.ok ? answer.blob() : undefined;
  };
  const got = useBytes(from ? read : undefined, from ?? "");
  if (!from) return <small>It is in a widget of yours. Open that widget to look at it.</small>;
  if (isBroken || got === null) return <small>It can't be shown here. Look at it before you tick it.</small>;
  if (!got) return <span className={styles.media} />;
  return kind === "video" ? (
    <video className={styles.media} src={got.url} controls muted onError={() => setBroken(true)} />
  ) : (
    <img className={styles.media} src={got.url} alt={say} onError={() => setBroken(true)} />
  );
}

export function Choices({ choices, chosen, onChoose }: Props) {
  const turn = (id: string, goes: boolean) => {
    const { [id]: _, ...rest } = chosen;
    onChoose(goes ? { ...rest, [id]: "" } : rest);
  };
  return GROUPS.map(({ title, about, kinds }) => {
    const all = choices.filter(({ kind }) => kinds.includes(kind));
    if (all.length === 0) return null;
    return (
      <section key={title} className={styles.list} aria-label={title}>
        <h3>{title}</h3>
        <p className={styles.dim}>{about}</p>
        <ul className={styles.choices}>
          {all.map((one) => {
            const goes = chosen[one.id] !== undefined;
            return (
              <li key={one.id}>
                {isMedia(one) && <Media of={one} />}
                <Tick checked={goes} onChange={({ target }) => turn(one.id, target.checked)}>
                  {one.say}
                  {one.more && <small>{one.more}</small>}
                </Tick>
                {goes && isMedia(one) && (
                  <Text
                    aria-label={`Who made ${one.say}`}
                    placeholder="Made by somebody else? Their name and the licence"
                    maxLength={160}
                    value={chosen[one.id]}
                    onChange={({ target }) => onChoose({ ...chosen, [one.id]: target.value })}
                  />
                )}
              </li>
            );
          })}
        </ul>
      </section>
    );
  });
}
