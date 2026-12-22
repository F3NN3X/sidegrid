// Google's fonts by name, from the list that comes with the app: looking for one asks nobody (tools/fonts.mjs makes it).
import { useEffect, useState } from "react";

export interface GoogleFont {
  name: string;
  kind: string;
  weights: number[];
  scripts: string[];
}

export const KINDS: Record<string, string> = {
  s: "Sans serif",
  r: "Serif",
  d: "Display",
  h: "Handwriting",
  m: "Monospace",
};

/** Such as `chinese-traditional`, in words. */
const inWords = (script: string) => script.charAt(0).toUpperCase() + script.slice(1).replace("-", ", ");

function read(text: string): GoogleFont[] {
  const [first = "", ...lines] = text.trim().split("\n");
  const scripts = first.split(" ").slice(2).map(inWords);
  return lines.map((line) => {
    const [name = "", kind = "", weights = "", own = ""] = line.split("|");
    return {
      name,
      kind,
      weights: [...weights].map((digit) => Number(digit) * 100),
      scripts: [...own].flatMap((letter) => scripts[letter.charCodeAt(0) - 97] ?? []),
    };
  });
}

let asked: Promise<GoogleFont[]> | undefined;

/** All of them, the ones that most people use first. It is loaded when somebody wants to see it. */
export function useGoogle(isWanted: boolean): GoogleFont[] | undefined {
  const [all, setAll] = useState<GoogleFont[]>();
  useEffect(() => {
    if (!isWanted) return;
    asked ??= import("../../../../crates/sidegrid-server/src/google_fonts.txt?raw").then((file) => read(file.default));
    asked.then(setAll).catch(() => {
      asked = undefined;
    });
  }, [isWanted]);
  return all;
}
