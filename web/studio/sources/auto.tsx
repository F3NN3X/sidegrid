import { useEffect, useState } from "react";
import { Choice } from "../../ui/choice.tsx";
import { Note } from "../../ui/note.tsx";
import { type Part, withPart } from "../files/at-sources.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { Fold } from "../form/fold.tsx";
import { Line } from "../form/line.tsx";
import { isItem } from "../form/settings.ts";
import { theLive } from "../live.ts";
import part from "./part.module.css";

/** Each with the list that has all of them, and what Auto takes. */
const PARTS: { part: Part; label: string; all: string; auto: string }[] = [
  { part: "cpu", label: "Processor", all: "cpus", auto: "Auto: the first" },
  { part: "gpu", label: "Graphics card", all: "gpus", auto: "Auto: the one that works the most" },
  { part: "adapter", label: "Network adapter", all: "net.adapters", auto: "Auto: the one that moves the most" },
];

/** What those in a list are called, each once: a part is chosen by its name. */
function useNames(list: string): readonly string[] {
  const [names, setNames] = useState<readonly string[]>([]);
  useEffect(
    () =>
      theLive().listen(list, (_, rows) => {
        const all = (Array.isArray(rows) ? rows : []).flatMap((row) =>
          isItem(row) && typeof row.name === "string" && row.name ? [row.name] : [],
        );
        const next = [...new Set(all)];
        setNames((before) => (before.join("\n") === next.join("\n") ? before : next));
      }),
    [list],
  );
  return names;
}

function One({ part, label, all, auto }: (typeof PARTS)[number]) {
  const { file, doc } = useFile("settings");
  const names = useNames(all);
  const chosen = doc?.pc?.[part];
  if (names.length === 0 && chosen === undefined) return null;
  // The one that was chosen stays while nobody says which there are.
  const isGone = chosen !== undefined && !names.some((name) => name.toLowerCase() === chosen.toLowerCase());
  const options = [
    { value: "", title: auto },
    ...(isGone ? [{ value: chosen, title: `${chosen}, not there now` }] : []),
    ...names.map((name) => ({ value: name.toLowerCase() === chosen?.toLowerCase() ? chosen : name, title: name })),
  ];
  return (
    <Line label={label} isWide>
      <Choice
        options={options}
        value={chosen ?? ""}
        disabled={!doc}
        onChange={({ target }) => file.change((now) => withPart(now, part, target.value || undefined))}
      />
    </Line>
  );
}

/** Which part of this PC a widget shows that has Auto chosen, for a PC with several. */
export function WhichAuto() {
  const { file: _, ...settings } = useFile("settings");
  const trouble = troubleOf(settings);
  return (
    <section aria-label="Which one Auto means" className={part.auto}>
      <Fold id="which-auto" title="Which one Auto means">
        <p className={part.lead}>
          A widget with Auto shows this one, and so do the values of one processor, graphics card or network adapter.
        </p>
        {PARTS.map((one) => (
          <One key={one.part} {...one} />
        ))}
        {trouble && <Note kind="alert">{trouble}</Note>}
      </Fold>
    </section>
  );
}
