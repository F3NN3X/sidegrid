import { useEffect, useRef, useState } from "react";
import type { Screen, WireFinding } from "../../formats/types.ts";
import { type State as Color, Dot } from "../../ui/dot.tsx";
import { Pop } from "../../ui/pop.tsx";
import type { State } from "../files/document.ts";
import { useDisplays } from "../frame/displays.ts";
import { hear } from "../frame/messages.tsx";
import styles from "./saved.module.css";

interface Now {
  color: Color;
  words: string;
  /** More about it, in a sentence. */
  about: string;
  /** What a screen reader says of it, when that isn't both of them. */
  heard?: string;
  /** Something isn't as it should be, so there is more to read. */
  isWrong?: boolean;
}

/** How a document stands: the screen, or the changes to a theme. */
type Stands = Pick<State<object>, "is" | "why" | "findings">;

/** Whether it is saved and where it is shown, in words. */
function nowOf({ is, why }: Stands, name: string, displays: ReturnType<typeof useDisplays>): Now {
  if (is === "gone" || displays === "gone") {
    const about = "You can go on. What you change is kept on this PC, and is saved when the server is back.";
    const heard = `The server doesn't answer. ${about}`;
    return { color: "warn", words: "The server is gone", about, heard, isWrong: true };
  }
  const wrong = (words: string, about: string): Now => ({ color: "warn", words, about, isWrong: true });
  if (is === "refused") return wrong("Not on the displays yet", why ?? "Something isn't right yet.");
  if (is === "late") return wrong("Saved, not on the displays yet", why ?? "They get it in a moment.");
  if (is === "waiting") return wrong("Not saved yet", why ?? "It is tried again.");
  if (is === "saving" || is === "reading") return { color: "none", words: "Saving", about: "It is being saved." };
  const on = (displays ?? []).filter((one) => one.connections > 0 && one.screen === name).map(({ title }) => title);
  if (on.length === 0)
    return { color: "none", words: "Saved", about: "Every change is saved. No display shows this screen now." };
  const about = `Every change is saved, and is on ${on.join(", ")} at once. Ctrl+Z takes it back.`;
  return { color: "ok", words: "Saved, live", about };
}

/** Where in the screen something was found, as people call it. */
export function placeOf(at: string, { pages }: Screen): { page?: string; card?: string; words: string } {
  const [, on, card] = /^pages\[(\d+)\](?:\.cards\[(\d+)\])?/.exec(at) ?? [];
  const page = on === undefined ? undefined : pages[Number(on)];
  return { page: page?.id, card: card && page?.cards[Number(card)]?.id, words: page?.title ?? "The screen" };
}

interface Props {
  state: Stands;
  /** As the checker saw it. Left out when it is something else that was changed: a place in that leads nowhere. */
  screen?: Screen;
  /** Such as `mine/desk`. */
  name: string;
  onGo?: (page: string, card?: string) => void;
}

/** Whether it is saved and live. When it isn't, a press says why, and leads to where it is. */
export function Saved({ state, screen, name, onGo }: Props) {
  const { color, words, about, heard = `${words}. ${about}`, isWrong } = nowOf(state, name, useDisplays());
  const [by, setBy] = useState<Element>();
  /** Not each time it is saved, but when it isn't, and when it is again. */
  const was = useRef(isWrong);
  useEffect(() => {
    if (was.current === isWrong || state.is === "saving") return;
    was.current = isWrong;
    hear(isWrong ? heard : words);
  }, [isWrong, words, heard, state.is]);
  const errors = state.is === "refused" ? state.findings.filter(({ level }) => level === "error") : [];
  const inside = (
    <>
      <Dot state={color} />
      <span>{words}</span>
    </>
  );
  if (!isWrong)
    return (
      <p className={styles.saved} data-tip={about}>
        {inside}
      </p>
    );
  return (
    <>
      <button
        type="button"
        className={styles.saved}
        aria-expanded={by !== undefined}
        onClick={(event) => setBy(event.currentTarget)}
      >
        {inside}
      </button>
      {by && (
        <Pop by={by} onClose={() => setBy(undefined)} role="dialog" aria-label={words} className={styles.why}>
          <p>{about}</p>
          {errors.map((finding) => (
            <Finding key={`${finding.at} ${finding.problem}`} finding={finding} screen={screen} onGo={onGo} />
          ))}
        </Pop>
      )}
    </>
  );
}

export const sentence = (words: string) => `${words.charAt(0).toUpperCase()}${words.slice(1)}.`;

function Finding({ finding, screen, onGo }: { finding: WireFinding } & Pick<Props, "screen" | "onGo">) {
  const { at, problem, fix } = finding;
  const { page, card, words } = screen ? placeOf(at, screen) : { words: "The theme" };
  const text = (
    <>
      <b>{words}</b>
      <span>{sentence(problem)}</span>
      {fix && <span>{sentence(fix)}</span>}
    </>
  );
  if (!page || !onGo) return <p className={styles.finding}>{text}</p>;
  return (
    <button
      type="button"
      className={styles.finding}
      onClick={(event) => {
        event.currentTarget.closest<HTMLElement>("[popover]")?.hidePopover();
        onGo(page, card);
      }}
    >
      {text}
    </button>
  );
}
