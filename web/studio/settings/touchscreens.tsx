import { useRef, useState } from "react";
import type { Display, Displays, WireTouchscreens } from "../../formats/types.ts";
import { Ask } from "../../ui/ask.tsx";
import { Button, Buttons } from "../../ui/button.tsx";
import { MenuButton } from "../../ui/menu.tsx";
import { Note } from "../../ui/note.tsx";
import { Rows, Row as Shown } from "../../ui/rows.tsx";
import { useWhen } from "../draw/when.ts";
import type { Doc } from "../files/document.ts";
import { useFile } from "../files/use.ts";
import { goInStudio, inApp, openHelpWindow } from "../frame/app.ts";
import { useDisplays } from "../frame/displays.ts";
import { idOf, nameOf, socketOf } from "../pick/touch/driver.tsx";
import { GiveBack } from "../pick/touch/give-back.tsx";
import { howOf } from "../pick/touch/how.ts";
import { takeOff, useTouchscreens } from "../pick/touch/server.ts";
import { isAt, type Touchscreen } from "../pick/touch/steps.ts";
import { Part } from "./part.tsx";
import type { Row } from "./rows.ts";

const EVERY = 2000;

/** Whose driver it has, and what that means. */
function driverOf({ ready, part, known }: Touchscreen): string {
  if (part) return "Only a part of it has the driver WinUSB, so Sidegrid can't read it.";
  if (!ready) return "Windows handles it.";
  return known
    ? "It has the driver WinUSB, so Sidegrid can read it."
    : "It has the driver WinUSB. It can be another device than a touchscreen: setting up touch finds that out.";
}

/** Every touchscreen that is plugged in, and those that displays had and that aren't there. */
export function Touchscreens({ row }: { row: Row }) {
  const { now, why } = useTouchscreens(EVERY);
  const { doc, file } = useFile("displays");
  const [gives, setGives] = useState<{ touchscreen: Touchscreen; display?: string }>();
  const displays = doc?.displays ?? [];
  const all = now?.touchscreens ?? [];
  const without = displays.filter(({ panel }) => panel && !all.some((one) => isAt(panel, one)));
  return (
    <Part row={row}>
      {why && <Note kind="alert">{why}</Note>}
      {now && doc && all.length === 0 && without.length === 0 && (
        <Note>
          <span>There is no touchscreen on USB now.</span>
          <Button onClick={() => void openHelpWindow("touch")}>Help with touch</Button>
        </Note>
      )}
      {now && doc && all.length + without.length > 0 && (
        <Rows label={row.title}>
          {all.map((one) => (
            <One
              key={one.port}
              touchscreen={one}
              holder={displays.find(({ panel }) => isAt(panel, one))}
              displays={displays}
              file={file}
              now={now}
              onGive={(display) => setGives({ touchscreen: one, display })}
            />
          ))}
          {without.map(({ id, title }) => (
            <Shown
              key={id}
              state={now.off ? "none" : "bad"}
              title={`That of “${title}”`}
              about="It isn't plugged in where it was."
              actions={<Button onClick={() => goInStudio(`screens/display/${id}/touch`)}>Open “{title}”</Button>}
            />
          ))}
        </Rows>
      )}
      {gives && <GiveBack {...gives} file={file} onClose={() => setGives(undefined)} />}
    </Part>
  );
}

interface OneProps {
  touchscreen: Touchscreen;
  /** The display that has it. */
  holder: Display | undefined;
  displays: readonly Display[];
  file: Doc<Displays>;
  now: WireTouchscreens;
  onGive: (display?: string) => void;
}

function One({ touchscreen, holder, displays, file, now, onGive }: OneProps) {
  const [takesOff, setTakesOff] = useState(false);
  const [notSaved, setNotSaved] = useState(false);
  const by = useRef<HTMLButtonElement>(null);
  const live = useDisplays();
  const isOpen = Array.isArray(live) && live.some(({ id, connections }) => id === holder?.id && connections > 0);
  const how = howOf(holder ?? NOBODY, now, useWhen(), isOpen);
  const { ready, part, known } = touchscreen;
  const whose = holder
    ? `“${holder.title}” has it. ${how ? `${how.words.replace(/\.$/, "")}.` : ""}`
    : "No display has it.";
  const canGo = inApp && known === true && (ready || part === true);
  return (
    <Shown
      state={how?.state}
      title={known || touchscreen.title ? nameOf(touchscreen) : "A device without a name"}
      about={`USB ID ${idOf(touchscreen)}, socket ${socketOf(touchscreen)}. ${driverOf(touchscreen)} ${whose}`}
    >
      {holder && takesOff ? (
        <Ask
          by={by}
          yes="Take it off"
          onYes={() => {
            setTakesOff(false);
            void takeOff(file, touchscreen).then((isSaved) => setNotSaved(!isSaved));
          }}
          onNo={() => setTakesOff(false)}
        >
          What was set up for it goes. It keeps its driver.
        </Ask>
      ) : (
        <Buttons>
          {holder && (
            <>
              <Button onClick={() => goInStudio(`screens/display/${holder.id}/touch`)}>Open “{holder.title}”</Button>
              <Button ref={by} onClick={() => setTakesOff(true)}>
                Take it off “{holder.title}”
              </Button>
            </>
          )}
          {!holder && <SetUp displays={displays} />}
          {canGo && <Button onClick={() => onGive(holder?.id)}>Give it back to Windows</Button>}
        </Buttons>
      )}
      {notSaved && <Note kind="alert">The displays can't be saved now. What is in the way is said under Screens.</Note>}
    </Shown>
  );
}

const NOBODY: Display = { id: "none", title: "", kind: "page" };

/** At the display it is for, in the studio. Only when several can be meant it is asked which. */
function SetUp({ displays }: { displays: readonly Display[] }) {
  const without = displays.filter(({ panel }) => !panel);
  const could = without.length > 0 ? without : displays;
  const go = (id: string) => goInStudio(`screens/display/${id}/set-up`);
  if (could.length === 0) return <Button onClick={() => goInStudio("screens")}>Add a display first</Button>;
  if (could.length === 1) return <Button onClick={() => go(could[0].id)}>Set up touch on “{could[0].title}”</Button>;
  return (
    <MenuButton label="Set up touch on" items={could.map(({ id, title }) => ({ id, title, onChoose: () => go(id) }))}>
      Set up touch on…
    </MenuButton>
  );
}
