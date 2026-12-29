// Keys to type with, on a display that has no others: a window of the app can't have the keyboard's focus. Each is a button of the theme, so
// a finger, a mouse, a touchscreen that is read over USB and a screen reader press it as any other. It says what was typed, and knows nothing
// of what that is for.
import { memo, type ReactNode, useMemo, useRef, useState } from "react";
import type { Fingers } from "../actions/fingers";
import type { Scope } from "../scope";
import { type Letters, lettersOf, nameOf, signs } from "./letters";
import { types } from "./stroke";

interface Given {
  /** Such as nb-NO. */
  language: string;
  scope: Scope;
  /** A letter, a digit, a sign or a space. */
  typed: (text: string) => void;
  /** Takes the last one away. */
  back: () => void;
  /** They step aside, and come back as they were. */
  isAway?: boolean;
  /** What ends the typing, in the last line. */
  children: ReactNode;
}

interface KeyGiven {
  says: string;
  wide?: number;
  goesOn?: boolean;
  fingers: Fingers;
  run: () => void;
  children?: ReactNode;
}

/** `run` can be another one each time: the key that is down goes on with what is there now. */
const Key = memo(function Key({ says, wide, goesOn, fingers, run, children }: KeyGiven) {
  const now = useRef(run);
  now.current = run;
  const ref = useMemo(() => types(fingers, () => now.current(), goesOn), [fingers, goesOn]);
  return (
    <button
      type="button"
      className="button"
      data-part="button"
      data-size="M"
      aria-label={says}
      style={{ flexGrow: wide }}
      ref={ref}
    >
      {children ?? <span data-part="text">{says}</span>}
    </button>
  );
});

/** As it is on every keyboard. No theme has an icon for it. */
const Erase = () => (
  <svg data-part="icon" viewBox="0 0 24 24" aria-hidden="true">
    <path d="M9 5h12v14H9l-6-7zM12 9.5l5 5M17 9.5l-5 5" />
  </svg>
);

type Shown = "own" | "latin" | "signs" | number;

function Keys({ letters, scope, typed, back, isAway, children }: Omit<Given, "language"> & { letters: Letters }) {
  const [shown, setShown] = useState<Shown>("own");
  /** The letters to come back to from digits and accents. */
  const [home, setHome] = useState<"own" | "latin">("own");
  const { fingers } = scope;
  const { own, latin = own, more } = letters;
  const lines = shown === "signs" ? signs : typeof shown === "number" ? more[shown] : shown === "own" ? own : latin;
  const longest = Math.max(...lines.map((line) => line.length));
  const isMore = typeof shown === "number";
  const isLast = isMore && shown === more.length - 1;
  const abc = (home === "latin" ? latin : own)[1].slice(0, 3).join("");
  const other = home === "own" ? "latin" : "own";
  const go = (to: "own" | "latin") => {
    setHome(to);
    setShown(to);
  };
  return (
    <fieldset className="typing" aria-label="Keyboard" dir="ltr" hidden={isAway}>
      {lines.map((line, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a line is its place.
        <div className="line" key={i}>
          <i style={{ flexGrow: (longest - line.length) / 2 }} />
          {line.map((letter) => (
            <Key key={letter} says={letter} fingers={fingers} run={() => typed(letter)} />
          ))}
          <i style={{ flexGrow: (longest - line.length) / 2 }} />
        </div>
      ))}
      <div className="line" data-last="">
        <Key
          says={shown === "signs" ? abc : "123"}
          wide={1.3}
          fingers={fingers}
          run={() => setShown(shown === "signs" ? home : "signs")}
        />
        <Key
          says={isLast ? abc : isMore ? "More accents" : "Accents"}
          wide={1.3}
          fingers={fingers}
          run={() => setShown(isLast ? home : isMore ? shown + 1 : 0)}
        >
          <span data-part="text">{isLast ? abc : isMore ? `${shown + 2}/${more.length}` : "áëñ"}</span>
        </Key>
        {letters.latin && (
          <Key
            says={(other === "latin" ? latin : own)[1].slice(0, 3).join("")}
            wide={1.3}
            fingers={fingers}
            run={() => go(other)}
          />
        )}
        <Key says="Space" wide={3} fingers={fingers} run={() => typed(" ")} />
        <Key says="Delete" wide={1.3} goesOn fingers={fingers} run={back}>
          <Erase />
        </Key>
        {children}
      </div>
    </fieldset>
  );
}

export function Keyboard({ language, ...given }: Given) {
  const [isLatin, setLatin] = useState(false);
  const letters = useMemo(() => lettersOf(isLatin ? "en" : language), [language, isLatin]);
  const { fingers } = given.scope;
  if (letters) return <Keys key={String(isLatin)} letters={letters} {...given} />;
  return (
    <div className="typing" data-none="" hidden={given.isAway}>
      <p>
        These keys have no letters for {nameOf(language)} yet. A phone or tablet as a display has its own keyboard, or
        search in the program itself.
      </p>
      <div className="line">
        <Key says="Use Latin letters" fingers={fingers} run={() => setLatin(true)} />
        {given.children}
      </div>
    </div>
  );
}
