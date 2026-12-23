import type { WireDisplay } from "../../formats/types.ts";
import { Icon, type IconName } from "../../ui/icon.tsx";
import { Note } from "../../ui/note.tsx";
import { Switch } from "../../ui/switch.tsx";
import type { Around } from "../draw/around.ts";
import { Picture } from "../draw/picture.tsx";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { MINE } from "../files/whole.ts";
import { Line } from "../form/line.tsx";
import { inApp, settingsChanged } from "../frame/app.ts";
import styles from "./first-run.module.css";

const TIPS: { icon: IconName; words: string; only?: "display" | "tray" }[] = [
  { icon: "tag", words: "Bookmark the display's page in its browser: it opens again from there.", only: "display" },
  { icon: "search", words: "Ctrl+K finds screens, pages, widgets, values and themes, and what can be done." },
  {
    icon: "power",
    words: "Sidegrid stays in the tray when you close this window, and your displays go on.",
    only: "tray",
  },
];

/** Off until somebody wants it. Only the app can do it. */
function WithWindows() {
  const { file, ...state } = useFile("settings");
  const put = async (login: boolean) => {
    file.change((doc) => ({ ...doc, start: { ...doc.start, login: login || undefined } }));
    if (await file.flush()) settingsChanged();
  };
  const trouble = troubleOf(state);
  return (
    <>
      <Line
        label="Start with Windows"
        hint="It starts in the tray when you sign in, so your displays come on by themselves."
      >
        <Switch
          checked={state.doc?.start?.login === true}
          disabled={!state.doc}
          onChange={({ target }) => void put(target.checked)}
        />
      </Line>
      {trouble && <Note kind="alert">{trouble}</Note>}
    </>
  );
}

interface Props {
  around: Around | undefined;
  made: { id: string; title: string } | undefined;
  display: WireDisplay | undefined;
  /** It is a window of the app, and has no page to open. */
  isWindow: boolean;
}

/** Says only what is so. */
function wordsOf({ made, display, isWindow }: Omit<Props, "around">): string {
  if (!made) return "You have made no screen here. In Screens you make one whenever you like.";
  if (!display) return `“${made.title}” is made. In Screens you add a display that shows it.`;
  if (display.screen !== MINE + made.id)
    return `“${made.title}” is made. ${display.title} doesn't show it yet: choose it in Screens.`;
  if (display.connections === 0)
    return `“${made.title}” is made. ${display.title} shows it as soon as its ${isWindow ? "window" : "page"} is open.`;
  return `“${made.title}” is live on ${display.title}. What you change in Edit is there at once.`;
}

export function Ready({ around, made, display, isWindow }: Props) {
  /** The tray is as the user has it. */
  const has = { display: display !== undefined && !isWindow, tray: useFile("settings").doc?.start?.tray !== false };
  const doc = made && around?.screens.get(MINE + made.id)?.doc;
  return (
    <>
      <p role="status">{wordsOf({ made, display, isWindow })}</p>
      {made && doc && <Picture className={styles.made} name={MINE + made.id} screen={doc} isLive />}
      {inApp && <WithWindows />}
      <ul className={styles.tips} aria-label="Good to know">
        {TIPS.filter(({ only }) => !only || has[only]).map(({ icon, words }) => (
          <li key={words}>
            <Icon name={icon} />
            {words}
          </li>
        ))}
      </ul>
    </>
  );
}
