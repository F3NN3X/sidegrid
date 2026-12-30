import { type ReactNode, useEffect, useState } from "react";
import { version } from "../../../package.json";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Note } from "../../ui/note.tsx";
import { Written } from "../frame/update/written.tsx";
import { Link, Part, Plain } from "./part.tsx";
import type { Row } from "./rows.ts";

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
  what,
  load,
  onClose,
  show,
}: {
  title: string;
  /** What it is, for when it can't be fetched. */
  what: string;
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
      {text === false && <Note kind="alert">Can't load {what}. Try again when the server reconnects.</Note>}
      {text && show(text)}
    </Dialog>
  );
}

const news = () => import("../../../CHANGELOG.md?raw");
const licences = () => import("./licences.txt?raw");

export function News({ row }: { row: Row }) {
  const [isOpen, setOpen] = useState(false);
  return (
    <Part row={row}>
      <Button onClick={() => setOpen(true)}>What's new</Button>
      {isOpen && (
        <Text
          title={row.title}
          what="release notes"
          load={news}
          onClose={() => setOpen(false)}
          show={(text) => <Written text={text} />}
        />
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
          what="licences"
          load={licences}
          onClose={() => setOpen(false)}
          show={(text) => <Plain label={row.title} text={text} size="long" />}
        />
      )}
    </Part>
  );
}
