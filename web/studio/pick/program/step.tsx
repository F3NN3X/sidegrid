import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { isEditor, ONLY_HERE } from "../../editor.ts";
import { useFile } from "../../files/use.ts";
import { Line } from "../../form/line.tsx";
import { Opener } from "../opener.tsx";
import { ProgramChooser } from "./chooser.tsx";
import { Exact } from "./exact.tsx";
import { useStarts } from "./known.ts";
import { calledBy, switchedOn } from "./list.ts";

interface Props {
  id: string;
  onChoose: (id: string) => void;
}

/** Which programs there are, and which of them may start, another PC isn't told. */
const Elsewhere = ({ id }: Props) => (
  <Note>
    <p>{id === "" ? "No program is chosen yet." : `It starts “${calledBy(id)}”, if that is allowed there.`}</p>
    <p>{ONLY_HERE}</p>
  </Note>
);

/** Which program a step starts, all of what that is, and why it would start nothing now. */
function Step({ id, onChoose }: Props) {
  const { file, doc } = useFile("settings");
  const starts = useStarts(false, doc?.safety);
  const { approved = [], commands, try: isTrial } = doc?.safety ?? {};
  const own = approved.find((one) => one.id === id);
  const lack = own && starts?.lacks[own.id];
  const isFromValue = id.includes("{");
  return (
    <>
      <Line isWide label="Program">
        <Opener
          popup="dialog"
          opens={(_, close) => (
            <ProgramChooser
              chosen={id}
              onClose={close}
              onChoose={(next) => {
                close();
                if (next !== id) onChoose(next);
              }}
            />
          )}
        >
          {own?.title ?? (id === "" || isFromValue ? "Choose one" : calledBy(id))}
        </Opener>
      </Line>
      {own && <Exact run={own.run} with={own.with} />}
      {doc && !own && id !== "" && (
        <Note>
          <p>
            {isFromValue
              ? "A value can't say which program is started, so this does nothing."
              : `This wants to start “${calledBy(id)}”, and that isn't allowed on this PC, so it does nothing. A screen from elsewhere, or a program you removed from your list, brings no permission.`}
          </p>
          <p>Choose a program here to allow it.</p>
        </Note>
      )}
      {lack && (
        <Note>
          <p>{lack}</p>
          <p>Settings has your list, under Safety.</p>
        </Note>
      )}
      {doc && own && !commands && (
        <Note>
          <p>Starting programs is switched off, so this does nothing yet. It is one switch for all displays.</p>
          <Button onClick={() => file.change(switchedOn)}>Switch it on</Button>
        </Note>
      )}
      {own && commands && isTrial && (
        <Note>
          <p>
            It is only written down now, and nothing starts. Settings says so under Safety, where it can be changed.
          </p>
        </Note>
      )}
    </>
  );
}

export const ProgramStep = isEditor ? Elsewhere : Step;
