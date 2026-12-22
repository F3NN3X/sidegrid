import { type ReactNode, useEffect, useState } from "react";
import { version } from "../../../package.json";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Note } from "../../ui/note.tsx";
import { Link, Part, Plain } from "./part.tsx";
import type { Row } from "./rows.ts";
import styles from "./settings.module.css";

export const Version = ({ row }: { row: Row }) => (
  <Part row={row}>
    <p>
      Version <span data-copy>{version}</span>
    </p>
  </Part>
);

export const Website = ({ row }: { row: Row }) => (
  <Part row={row}>
    <Link to="https://sidegrid.themely.dev">sidegrid.themely.dev</Link>
  </Part>
);

/** A long text, fetched when it is wanted. */
function Text({
  title,
  load,
  onClose,
  show,
}: {
  title: string;
  load: () => Promise<{ default: string }>;
  onClose: () => void;
  show: (text: string) => ReactNode;
}) {
  const [text, setText] = useState<string | false>();
  useEffect(() => {
    load().then(
      ({ default: found }) => setText(found),
      () => setText(false),
    );
  }, [load]);
  return (
    <Dialog title={title} isWide onClose={onClose}>
      {text === false && <Note kind="alert">It can't be read now. Try again when the server answers.</Note>}
      {text && show(text)}
    </Dialog>
  );
}

const news = () => import("../../../CHANGELOG.md?raw");
const licences = () => import("./licences.txt?raw");

/** The few things that are written in it: a heading, a point and a sentence. */
const Written = ({ text }: { text: string }) => (
  <div className={styles.news} data-copy>
    {text.split("\n").map((line, at) => {
      const key = `${at}`;
      if (line.startsWith("## ")) return <h3 key={key}>{line.slice(3)}</h3>;
      if (line.startsWith("- "))
        return (
          <p key={key} className={styles.point}>
            {line.slice(2)}
          </p>
        );
      return line && !line.startsWith("# ") ? <p key={key}>{line}</p> : null;
    })}
  </div>
);

export function News({ row }: { row: Row }) {
  const [isOpen, setOpen] = useState(false);
  return (
    <Part row={row}>
      <Button onClick={() => setOpen(true)}>Read what is new</Button>
      {isOpen && (
        <Text title={row.title} load={news} onClose={() => setOpen(false)} show={(text) => <Written text={text} />} />
      )}
    </Part>
  );
}

export function Licences({ row }: { row: Row }) {
  const [isOpen, setOpen] = useState(false);
  return (
    <Part row={row}>
      <p>
        The weather comes from <Link to="https://api.met.no/">MET Norway</Link> and{" "}
        <Link to="https://open-meteo.com/">Open-Meteo</Link>, both under{" "}
        <Link to="https://creativecommons.org/licenses/by/4.0/">CC BY 4.0</Link>.
      </p>
      <Button onClick={() => setOpen(true)}>Show all licences</Button>
      {isOpen && (
        <Text
          title={row.title}
          load={licences}
          onClose={() => setOpen(false)}
          show={(text) => <Plain label={row.title} text={text} size="long" />}
        />
      )}
    </Part>
  );
}
