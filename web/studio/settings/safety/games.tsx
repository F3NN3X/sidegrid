// Safety's part about games: those that no shop on this PC knows, each with one of the programs that may start.
import { useRef, useState } from "react";
import type { OwnGame, Settings } from "../../../formats/types.ts";
import { Ask } from "../../../ui/ask.tsx";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Rows, Row as Thing } from "../../../ui/rows.tsx";
import { put } from "../../files/fields.ts";
import { useFile } from "../../files/use.ts";
import { Line } from "../../form/line.tsx";
import { PictureButton } from "../../pick/picture/button.tsx";
import { PictureDialog } from "../../pick/picture/dialog.tsx";
import { newId } from "../../pick/program/list.ts";
import { Part } from "../part.tsx";
import type { Row } from "../rows.ts";

/** As schemas/settings.schema.json has it. */
const MOST = { title: 60, all: 200 };
const PICTURES = [
  { key: "picture", title: "Cover", size: { width: 600, height: 900 } },
  { key: "wide", title: "Wide picture", size: { width: 1920, height: 620 } },
] as const;

const changed =
  (change: (all: OwnGame[]) => OwnGame[]) =>
  (doc: Settings): Settings => {
    const own = change(doc.games?.own ?? []);
    return put(doc, "games", own.length > 0 ? { own } : undefined);
  };
const replaced = (next: OwnGame) => changed((all) => all.map((one) => (one.id === next.id ? next : one)));

export function OwnGames({ row }: { row: Row }) {
  const { file, doc } = useFile("settings");
  const [isAdding, setAdding] = useState(false);
  const { own = [] } = doc?.games ?? {};
  return (
    <Part row={row}>
      {own.length > 0 && (
        <Rows label={row.title}>
          {own.map((game) => (
            <One key={game.id} game={game} />
          ))}
        </Rows>
      )}
      <Button icon="plus" disabled={!doc || own.length >= MOST.all} onClick={() => setAdding(true)}>
        Add a game
      </Button>
      {isAdding && (
        <GameForm
          onDone={(made) => file.change(changed((all) => [...all, { id: newId(made.title), ...made }]))}
          onClose={() => setAdding(false)}
        />
      )}
    </Part>
  );
}

function One({ game }: { game: OwnGame }) {
  const { file, doc } = useFile("settings");
  const [doing, setDoing] = useState<"change" | "remove">();
  const byRemove = useRef<HTMLButtonElement>(null);
  const program = doc?.safety?.approved?.find(({ id }) => id === game.program);
  const remove = () => file.change(changed((all) => all.filter(({ id }) => id !== game.id)));
  return (
    <Thing
      title={game.title}
      tip={game.title}
      about={program ? `Starts ${program.title}` : "Starts nothing"}
      actions={
        <>
          <Button kind="bare" icon="edit" tip={`Change ${game.title}`} onClick={() => setDoing("change")} />
          <Button
            ref={byRemove}
            kind="bare"
            icon="trash"
            aria-label={`Remove ${game.title}`}
            tip={doing === "remove" ? undefined : "Remove"}
            onClick={() => setDoing("remove")}
          />
        </>
      }
    >
      {PICTURES.map(({ key, title, size }) => (
        <Line isWide key={key} label={title}>
          <PictureButton
            none="Choose"
            value={game[key]}
            opens={(close) => (
              <PictureDialog
                title={title}
                value={game[key]}
                takes={[]}
                size={size}
                onUse={async (picture) => {
                  if (!picture.startsWith("mine/"))
                    return "Add the picture to your library first, and choose it there.";
                  file.change(replaced({ ...game, [key]: picture }));
                  return undefined;
                }}
                onClose={close}
              />
            )}
          />
          {game[key] && (
            <Button
              kind="bare"
              icon="close"
              tip={`No ${title.toLowerCase()}`}
              onClick={() => file.change(replaced(put(game, key, undefined)))}
            />
          )}
        </Line>
      ))}
      {doc && !program && <Note>Its program isn't on your list any more. Choose another one.</Note>}
      {doing === "remove" && (
        <Ask by={byRemove} yes="Remove" onNo={() => setDoing(undefined)} onYes={remove}>
          <p>{game.title} isn't among your games then. The program stays on this PC and on your list.</p>
        </Ask>
      )}
      {doing === "change" && (
        <GameForm
          own={game}
          onDone={(made) => file.change(replaced({ ...game, ...made }))}
          onClose={() => setDoing(undefined)}
        />
      )}
    </Thing>
  );
}

interface FormProps {
  own?: OwnGame;
  onDone: (made: Pick<OwnGame, "title" | "program">) => void;
  onClose: () => void;
}

function GameForm({ own, onDone, onClose }: FormProps) {
  const { doc } = useFile("settings");
  const programs = doc?.safety?.approved ?? [];
  const [title, setTitle] = useState(own?.title ?? "");
  const [chosen, choose] = useState(own?.program);
  const program = programs.find(({ id }) => id === chosen) ?? programs[0];
  return (
    <Dialog
      help="programs/games"
      title={own ? `Change ${own.title}` : "Add a game"}
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button
            kind="main"
            disabled={!program || title.trim() === ""}
            onClick={() => {
              if (program) onDone({ title: title.trim(), program: program.id });
              onClose();
            }}
          >
            {own ? "Save" : "Add"}
          </Button>
        </>
      }
    >
      <Field label="Name">
        <Text value={title} maxLength={MOST.title} onChange={({ target }) => setTitle(target.value)} />
      </Field>
      {programs.length > 0 ? (
        <Field label="Starts" hint="One of the programs a key may start.">
          <Choice
            options={programs.map(({ id, title }) => ({ value: id, title }))}
            value={program?.id}
            onChange={({ target }) => choose(target.value)}
          />
        </Field>
      ) : (
        <Note>Allow its program first, under Programs a key may start.</Note>
      )}
    </Dialog>
  );
}
