import { type CSSProperties, type Ref, useImperativeHandle, useLayoutEffect, useRef, useState } from "react";
import styles from "./file.module.css";

/** What is wrong, and on which line. */
export interface Mistake {
  line: number;
  problem: string;
  fix?: string;
}

export interface Lines {
  /** Goes to this line, and puts what is typed there. */
  go: (line: number, takesFocus?: boolean) => void;
}

/** As in file.module.css: how high a line is, and what is over the first, in px. */
const [HIGH, OVER] = [18, 8];
/** So many lines stay over the one that is gone to. */
const ABOVE = 4;

function countOf(text: string): number {
  let count = 1;
  for (let at = text.indexOf("\n"); at >= 0; at = text.indexOf("\n", at + 1)) count++;
  return count;
}

/** Where a line begins and ends. */
function placeOf(text: string, line: number): [from: number, to: number] {
  let from = 0;
  for (let n = 1; n < line; n++) {
    const next = text.indexOf("\n", from);
    if (next < 0) break;
    from = next + 1;
  }
  const to = text.indexOf("\n", from);
  return [from, to < 0 ? text.length : to];
}

interface Props {
  ref: Ref<Lines>;
  label: string;
  /** What is in it as long as nothing else is typed. Another one is put there, and where the user was stays. */
  text: string;
  isReadOnly: boolean;
  wrong: readonly Mistake[];
  onType: (text: string) => void;
  /** Escape was pressed in it. */
  onLeave: () => void;
}

/**
 * A plain field with the number of each line. The browser has what is typed, and only the numbers that are seen are drawn: a file can have
 * ten thousand lines.
 */
export function TextField({ ref, label, text, isReadOnly, wrong, onType, onLeave }: Props) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [begins] = useState(text);
  const [count, setCount] = useState(() => countOf(text));
  const [view, setView] = useState({ top: 0, height: 0 });
  const look = () => {
    const node = field.current as HTMLTextAreaElement;
    const [top, height] = [node.scrollTop, node.clientHeight];
    setView((now) => (now.top === top && now.height === height ? now : { top, height }));
  };
  const looks = useRef(look);
  looks.current = look;
  useLayoutEffect(() => {
    const observer = new ResizeObserver(() => looks.current());
    observer.observe(field.current as Element);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    const node = field.current as HTMLTextAreaElement;
    if (node.value === text) return;
    const { scrollTop, scrollLeft, selectionStart } = node;
    node.value = text;
    node.setSelectionRange(selectionStart, selectionStart);
    node.scrollTo(scrollLeft, scrollTop);
    setCount(countOf(text));
    looks.current();
  }, [text]);
  useImperativeHandle(ref, () => ({
    go(line, takesFocus = true) {
      const node = field.current as HTMLTextAreaElement;
      const [from, to] = placeOf(node.value, line);
      if (takesFocus) node.focus();
      node.setSelectionRange(from, to);
      node.scrollTo(0, Math.max(0, (line - 1 - ABOVE) * HIGH));
      look();
    },
  }));
  const first = Math.max(0, Math.floor((view.top - OVER) / HIGH));
  const most = Math.min(count - first, Math.ceil(view.height / HIGH) + 2);
  const seen = Array.from({ length: Math.max(0, most) }, (_, i) => first + i + 1);
  const isWrong = new Set(wrong.map(({ line }) => line));
  return (
    <div className={styles.text}>
      <div
        className={styles.numbers}
        aria-hidden="true"
        style={{ "--digits": Math.max(2, String(count).length) } as CSSProperties}
      >
        <div style={{ translate: `0 ${first * HIGH - view.top}px` }}>
          {seen.map((line) => (
            <span key={line} data-wrong={isWrong.has(line) || undefined}>
              {line}
            </span>
          ))}
        </div>
      </div>
      <textarea
        ref={field}
        aria-label={label}
        aria-invalid={wrong.length > 0}
        defaultValue={begins}
        readOnly={isReadOnly}
        wrap="off"
        spellCheck={false}
        autoComplete="off"
        autoCapitalize="off"
        onScroll={look}
        onInput={({ currentTarget: { value } }) => {
          setCount(countOf(value));
          onType(value);
        }}
        onKeyDown={(event) => {
          if (event.key !== "Escape") return;
          event.preventDefault();
          event.stopPropagation();
          onLeave();
        }}
      />
    </div>
  );
}
