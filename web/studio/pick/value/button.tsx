import { useEffect, useMemo, useRef, useState } from "react";
import { useField } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Pop } from "../../../ui/pop.tsx";
import opener from "../opener.module.css";
import styles from "./button.module.css";
import { find, type Only } from "./found.ts";
import { Hidden } from "./hidden.tsx";
import { ValueList } from "./list.tsx";
import { useNameOf, useValues } from "./now.ts";
import { Others } from "./others.tsx";

interface ListProps {
  by: Element;
  chosen: string;
  only?: Only;
  /** What none is called. Left out: one has to be chosen. */
  none?: string;
  /** What isn't offered. */
  used?: ReadonlySet<unknown>;
  onChoose: (value: string) => void;
  onClose: () => void;
}

/** Every value there is, over the rest until one is chosen. */
function ValuePop({ by, chosen, only, none, used, onChoose, onClose }: ListProps) {
  const [asked, ask] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const offered = useValues(only);
  const all = useMemo(
    () => (used?.size ? offered.filter(({ id }) => id === chosen || !used.has(id)) : offered),
    [offered, used, chosen],
  );
  const found = useMemo(() => {
    // Where somebody is now comes first, as long as nothing is looked for.
    const now = asked ? undefined : all.find((one) => one.id === chosen);
    return now ? [now, ...all.filter((one) => one !== now)] : find(all, asked);
  }, [all, asked, chosen]);
  // Not before it is open: what can't be seen takes no focus.
  useEffect(() => box.current?.querySelector("input")?.focus(), []);
  return (
    <Pop by={by} className={styles.pop} onClose={onClose}>
      <div ref={box} className={styles.box}>
        <ValueList
          {...{ found, asked, chosen, none }}
          onAsk={ask}
          onChoose={(value) => {
            // First the focus goes back to where it was.
            box.current?.closest<HTMLElement>("[popover]")?.hidePopover();
            onChoose(value?.id ?? "");
          }}
        />
        <Others />
        <Hidden />
      </div>
    </Pop>
  );
}

interface Props extends Omit<ListProps, "by" | "onClose"> {
  /** What is on the button. Left out: the value that is chosen. */
  label?: string;
}

/** A button with the value that is chosen, which opens the list of all of them. */
export function ValueButton({ label, ...list }: Props) {
  const [by, setBy] = useState<Element>();
  const nameOf = useNameOf();
  const { id, ...described } = useField();
  const { chosen } = list;
  return (
    <>
      <button
        {...described}
        type="button"
        id={label ? undefined : id}
        className={label ? styles.add : opener.opener}
        aria-haspopup="listbox"
        aria-expanded={by !== undefined}
        data-tip={label ? undefined : chosen || undefined}
        // What is filled in next stands under it.
        data-tip-side="top"
        onClick={(event) => setBy(event.currentTarget)}
      >
        {label && <Icon name="plus" />}
        <span>{label ?? (chosen ? nameOf(chosen) : (list.none ?? "Choose a value"))}</span>
        {!label && <Icon name="down" />}
      </button>
      {by && <ValuePop {...list} by={by} onClose={() => setBy(undefined)} />}
    </>
  );
}
