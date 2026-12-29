import { useRef, useState } from "react";
import type { Display, Displays, WireDisplay } from "../../formats/types.ts";
import { Ask } from "../../ui/ask.tsx";
import { Button, Buttons } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Field } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { NumberField } from "../../ui/number.tsx";
import { Segments } from "../../ui/segments.tsx";
import { Slider } from "../../ui/slider.tsx";
import { Switch } from "../../ui/switch.tsx";
import type { Doc } from "../files/document.ts";
import { Name } from "../form/name.tsx";
import { replace } from "../frame/address.ts";
import { showName } from "../frame/control.ts";
import type { Touchscreens } from "../pick/touch/server.ts";
import { remove, set } from "./changes.ts";
import { wordsOf } from "./display-card.tsx";
import { More, Turn } from "./display-more.tsx";
import { Touch } from "./touch/touch.tsx";
import type { Moved } from "./window/fits.tsx";
import type { Instead } from "./window/instead.ts";
import { isClosed, type Seen, type Takeover } from "./window/shown-by.ts";
import { Where } from "./window/where.tsx";

/** What they are when nothing is said: see schemas/display.schema.json. */
const [REST, BRIGHT] = [5, 100];
/** What dimming begins with. */
const DIM = { minutes: 10, brightness: 20 };
const EFFECTS = [
  { value: "all", title: "All" },
  { value: "calm", title: "Calm" },
  { value: "none", title: "None" },
] as const;

interface Props {
  display: WireDisplay;
  /** Its settings. */
  own: Display;
  file: Doc<Displays>;
  /** The screens it can be given. */
  screens: { value: string; title: string }[];
  /** The pages of the one it shows. */
  pages: readonly { id: string; title: string }[];
  touchscreens: Touchscreens;
  /** What Rust Panel shows. */
  seen: Seen;
  takeover: Takeover;
  /** What the address asks for: "new" was only just added, and the rest is of its touch. */
  asked?: string;
  /** The monitor that may be there in place of its own. */
  instead?: Instead;
  onNotInstead: () => void;
  onInsteadOver: () => void;
  onMoved: (moved: Moved) => void;
  onShow: (screen: string | undefined) => void;
  /** Opens the screen it shows. Left out: that isn't one of the user's. */
  onEdit?: () => void;
  onSendAway: () => void;
  onLetIn: () => void;
  onClose: () => void;
}

/** A display's own settings: only those that it obeys. */
export function DisplayDetails({ display, own, file, screens, pages, onShow, onEdit, asked, ...more }: Props) {
  const { id } = own;
  /** What is asked about: another window can send it away meanwhile, and then this is no yes to remove it. */
  const [asks, setAsks] = useState<"away" | "remove">();
  const by = useRef<HTMLButtonElement>(null);
  const put = (next: Partial<Display>, as?: string) => file.change(set(id, next), { as: as && `${id} ${as}` });
  /** What is as usual isn't written. */
  const flip = (key: keyof Display, usual: boolean) => ({
    checked: own[key] === undefined ? usual : own[key] === true,
    onChange: (event: { target: HTMLInputElement }) =>
      put({ [key]: event.target.checked === usual ? undefined : event.target.checked }),
  });
  const { idle } = own;
  const isPaired = display.paired;
  /** A window is sent away also before it was ever open, as when it came with a backup: else it would open some day. */
  const isWindow = own.kind === "window";
  const goesAway = isPaired || isWindow;
  const done = () => {
    setAsks(undefined);
    if (asks !== (goesAway ? "away" : "remove")) return;
    if (goesAway) return more.onSendAway();
    more.onClose();
    file.change(remove(id));
  };
  return (
    <Details
      title={own.title}
      about={
        display.secure
          ? "Connected by https"
          : wordsOf(display, isWindow, own.taken !== undefined && isClosed(id, more.seen))[1]
      }
      help="displays/what-it-shows"
      onClose={more.onClose}
    >
      {asked === "new" && !own.panel && (
        <Group>
          <Note>
            <span>If touch isn't working, run touch setup.</span>
            <Button onClick={() => replace("screens", "display", id, "set-up")}>Set up touch</Button>
          </Note>
        </Group>
      )}
      <Group>
        <Name
          title={own.title}
          onName={(title) => file.change(set(id, { title }), { as: `${id} title`, isTyped: true })}
        />
        {asks ? (
          <Ask
            by={by}
            yes={asks === "away" ? (isWindow ? "Close window" : "Unpair") : "Remove"}
            onYes={done}
            onNo={() => setAsks(undefined)}
          >
            {asks === "remove"
              ? "Removing this display also deletes its settings."
              : isWindow
                ? "Closes this window and keeps the display settings."
                : "This display will go blank. Pair it again with a new code to reconnect. Its settings will be kept."}
          </Ask>
        ) : (
          <Buttons>
            {onEdit && (
              <Button icon="edit" onClick={onEdit}>
                Edit screen
              </Button>
            )}
            {display.connections > 0 && <Button onClick={() => void showName(id)}>Identify display</Button>}
            {!goesAway && <Button onClick={more.onLetIn}>Pair again</Button>}
            <Button ref={by} onClick={() => setAsks(goesAway ? "away" : "remove")}>
              {isWindow ? "Close window" : goesAway ? "Unpair" : "Remove"}
            </Button>
          </Buttons>
        )}
      </Group>
      <Where
        own={own}
        isPaired={isPaired}
        isOpen={display.connections > 0}
        file={file}
        seen={more.seen}
        takeover={more.takeover}
        instead={more.instead}
        onNotInstead={more.onNotInstead}
        onInsteadOver={more.onInsteadOver}
        onMoved={more.onMoved}
      />
      <Touch
        own={own}
        file={file}
        isPaired={isPaired}
        isOpen={display.connections > 0}
        touchscreens={more.touchscreens}
        asked={asked}
      />
      <Group title="Display content">
        <Field label="Screen">
          <Choice
            value={own.screen ?? ""}
            options={[{ value: "", title: "Default screen" }, ...screens]}
            onChange={(event) => onShow(event.target.value || undefined)}
          />
        </Field>
        <Field label="Page">
          <Choice
            value={own.page ?? ""}
            options={[
              { value: "", title: "Follow rules and gestures" },
              ...pages.map((page) => ({ value: page.id, title: `Always ${page.title}` })),
            ]}
            onChange={(event) => put({ page: event.target.value || undefined })}
          />
        </Field>
        {!own.page && (
          <>
            <Field label="Rules change its page" across>
              <Switch {...flip("rules", true)} />
            </Field>
            {own.rules !== false && (
              <Field label="Pause rules after touch (minutes)" across>
                <NumberField
                  value={own.rest ?? REST}
                  min={0}
                  max={120}
                  onValue={(rest = REST) => put({ rest: rest === REST ? undefined : rest })}
                />
              </Field>
            )}
          </>
        )}
      </Group>
      <Group title="On the display">
        <Field label="Page dots, and swipe between pages" across>
          <Switch {...flip("dots", false)} />
        </Field>
        <Field label="Page rail and pinned widgets" across>
          <Switch {...flip("pinned", true)} />
        </Field>
        <Field label="Island" across>
          <Switch {...flip("island", true)} />
        </Field>
        <Turn label="Mouse pointer" value={own.cursor} usual={true} onValue={(cursor) => put({ cursor })} />
        <Field label="Theme effects" across>
          <Segments
            options={EFFECTS}
            value={own.effects ?? "all"}
            onValue={(effects) => put({ effects: effects === "all" ? undefined : effects })}
          />
        </Field>
        {!isWindow && (
          <Turn
            label="Full screen on first tap"
            hint="Not on iPhone: its browsers can't."
            value={own.full}
            usual={false}
            onValue={(full) => put({ full })}
          />
        )}
        <Field label="Blur" hint="Blur the background behind alerts, the island and transparent cards." across>
          <Switch {...flip("blur", true)} />
        </Field>
      </Group>
      <Group title="Light">
        <Field label="Brightness">
          <Slider
            unit="%"
            value={own.brightness ?? BRIGHT}
            onValue={(value) => put({ brightness: value === BRIGHT ? undefined : value }, "brightness")}
          />
        </Field>
        <Field label="Dim when idle" across>
          <Switch checked={idle !== undefined} onChange={(e) => put({ idle: e.target.checked ? DIM : undefined })} />
        </Field>
        {idle && (
          <>
            <Field label="After (minutes)" across>
              <NumberField
                value={idle.minutes}
                min={1}
                max={1440}
                onValue={(minutes = DIM.minutes) => put({ idle: { ...idle, minutes } })}
              />
            </Field>
            <Field label="Dimmed brightness">
              <Slider
                unit="%"
                value={idle.brightness}
                onValue={(brightness) => put({ idle: { ...idle, brightness } }, "dimmed")}
              />
            </Field>
          </>
        )}
        {!isWindow && (
          <Turn
            label="Keep device awake"
            hint="Only in a browser on this PC or at an https address. On a tablet that opens an http address, turn off its screen timeout instead."
            value={own.awake}
            usual={false}
            onValue={(awake) => put({ awake })}
          />
        )}
        <Turn
          label="Pixel shift"
          hint="Shifts the image one pixel per minute to help prevent burn-in."
          value={own.shift}
          usual={false}
          onValue={(shift) => put({ shift })}
        />
      </Group>
      <Group title="Touch permissions" help="displays/touch-permissions">
        <Field label="Answer coding agents" across>
          <Switch {...flip("answer", false)} />
        </Field>
        <Field label="Press Stream Deck keys" across>
          <Switch {...flip("press", false)} />
        </Field>
      </Group>
      <More own={own} put={put} file={file} pages={pages} />
    </Details>
  );
}
