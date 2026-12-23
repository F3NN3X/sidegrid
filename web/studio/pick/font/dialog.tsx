import { type ReactNode, useEffect, useRef, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { isEditor } from "../../editor.ts";
import { useDrop } from "../../frame/drop.ts";
import { add } from "../picture/mine.ts";
import { Facts, weightsInWords } from "./facts.tsx";
import styles from "./font.module.css";
import { type GoogleFont, KINDS, useGoogle } from "./google.ts";
import { type Row, Rows } from "./list.tsx";
import { discard, fetchFont, fontBy, MINE, type OwnFont, useFonts } from "./mine.ts";
import { type Letters, lettersOf } from "./sample.tsx";

type From = "theme" | "mine" | "google";

/** A font that the theme has itself. */
export interface OfTheme {
  id: string;
  title: string;
  letters?: Letters;
}

interface Props {
  title: string;
  /** The theme's name for one of its own, or `mine/` and the name of one in the library. Undefined: none was chosen. */
  value: string | undefined;
  /** Left out: only one of the library can be used here. */
  ofTheme?: OfTheme[];
  onUse: (font: string) => void;
  onClose: () => void;
  /** The page in the font that is chosen now. Nothing of that is kept, and no display shows it. */
  children: (font: string | undefined) => ReactNode;
}

const ANY = "any";

/** The one place to choose a font: the theme's own, the user's, and Google's. It is seen on the page before anything is changed. */
export function FontDialog({ title, value, ofTheme, onUse, onClose, children }: Props) {
  const [from, setFrom] = useState<From>(
    value && !value.startsWith(MINE) ? "theme" : value ? "mine" : ofTheme ? "theme" : "mine",
  );
  const [font, setFont] = useState(value);
  /** One of Google's that isn't here yet, and is only looked at in the list. */
  const [wanted, setWanted] = useState<GoogleFont>();
  const [asked, ask] = useState("");
  const [kind, setKind] = useState(ANY);
  const [script, setScript] = useState(ANY);
  const [why, setWhy] = useState<string[]>([]);
  const [busy, setBusy] = useState<string>();
  const input = useRef<HTMLInputElement>(null);
  const { fonts, why: whyNone, again } = useFonts();
  const google = useGoogle(from === "google");
  /** Those that were fetched here to be seen. What isn't used in the end goes again. */
  const fetched = useRef(new Set<string>());
  const isOpen = useRef(true);
  /** The keys go on here when the button that was pressed is gone, or was off for a while. */
  const foot = useRef<HTMLButtonElement>(null);
  const getter = useRef<HTMLButtonElement>(null);
  const goOn = useRef(false);
  useEffect(() => {
    if (busy || !goOn.current) return;
    goOn.current = false;
    const { activeElement } = document;
    if (activeElement !== document.body && !activeElement?.matches("dialog, :disabled")) return;
    const from = foot.current?.closest("dialog")?.querySelector<HTMLElement>('[role="radio"][tabindex="0"]');
    ([getter.current, foot.current].find((one) => one && !one.disabled) ?? from)?.focus();
  }, [busy]);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
      const left = [...fetched.current];
      fetched.current.clear();
      void discard(left);
    };
  }, []);

  const choose = (next: string) => {
    setWhy([]);
    setWanted(undefined);
    setFont(next);
  };
  const bring = async (list: Iterable<File>) => {
    const files = [...list];
    if (files.length === 0) return;
    setWhy([]);
    setBusy("Adding");
    const not: string[] = [];
    let first: string | undefined;
    for (const file of files) {
      const done = await add(file, { width: 1, height: 1 });
      if (typeof done === "string") not.push(files.length > 1 ? `${file.name}: ${done}` : done);
      else if (!done.name.endsWith(".woff2")) not.push(`${file.name} is no font. It is in your library now.`);
      else first ??= done.name.replace(/\.woff2$/, "");
    }
    await again();
    if (first) {
      choose(`${MINE}${first}`);
      setFrom("mine");
    }
    setWhy(not);
    setBusy(undefined);
  };
  const isOver = useDrop(busy ? undefined : (files) => void bring(files));
  const get = async ({ name }: GoogleFont) => {
    setWhy([]);
    setBusy("Getting it");
    goOn.current = true;
    const done = await fetchFont(name);
    if (typeof done !== "string" && !done.had) fetched.current.add(done.id);
    if (!isOpen.current) {
      const left = [...fetched.current];
      fetched.current.clear();
      return discard(left);
    }
    if (typeof done === "string") setWhy([done]);
    else {
      await again();
      choose(`${MINE}${done.id}`);
    }
    setBusy(undefined);
  };
  const use = async () => {
    if (!font) return;
    if (font.startsWith(MINE)) {
      // Another window can have thrown it away since it was seen here.
      setBusy("One moment");
      goOn.current = true;
      const now = await again();
      if (!isOpen.current) return;
      setBusy(undefined);
      if (now.why) return setWhy([now.why]);
      if (!fontBy(now.fonts, font.slice(MINE.length)))
        return setWhy(["This font isn't in your library any more. Choose another one, or get it again."]);
    }
    fetched.current.delete(font.slice(MINE.length));
    onUse(font);
    onClose();
  };

  const own = font?.startsWith(MINE) ? fontBy(fonts, font.slice(MINE.length)) : undefined;
  const isLost = font?.startsWith(MINE) && fonts !== undefined && !own;
  const words = asked.toLowerCase().split(/\s+/).filter(Boolean);
  const isFound = (name: string) => words.every((word) => name.toLowerCase().includes(word));
  const here = (name: string): OwnFont | undefined => fonts?.find(({ about, title }) => about.google && title === name);
  const rows: Record<From, () => Row[]> = {
    theme: () => (ofTheme ?? []).map((one) => ({ ...one, about: "" })),
    mine: () =>
      (fonts ?? []).map(({ id, title, about }) => ({
        id: `${MINE}${id}`,
        title,
        about: about.google ? "Google" : about.faces.length > 1 ? `${about.faces.length} weights` : "Your own",
        letters: lettersOf(id),
      })),
    google: () =>
      (google ?? [])
        .filter((one) => kind === ANY || one.kind === kind)
        .filter((one) => script === ANY || one.scripts.includes(script))
        .map(({ name, kind }) => {
          const mine = here(name);
          return {
            id: name,
            title: name,
            about: mine ? "On this PC" : (KINDS[kind] ?? ""),
            letters: mine && lettersOf(mine.id),
          };
        }),
  };
  const chosen =
    from === "google" ? (wanted?.name ?? (own?.about.google ? own.title : undefined)) : own ? `${MINE}${own.id}` : font;
  const onChoose = (id: string) => {
    if (from !== "google") return choose(id);
    const mine = here(id);
    if (mine) return choose(`${MINE}${mine.id}`);
    setWhy([]);
    setWanted(google?.find(({ name }) => name === id));
  };
  const scripts = [...new Set(google?.flatMap((one) => one.scripts))].sort();
  const none = asked ? (
    <p>Nothing is called this.</p>
  ) : from === "mine" ? (
    <p>{whyNone ?? (fonts ? "You have no font yet. Add one from this PC, or get one of Google's." : "One moment.")}</p>
  ) : (
    <p>{google ? "There is none like this." : "One moment."}</p>
  );
  return (
    <Dialog
      help="themes/fonts"
      title={title}
      isWide
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button
            ref={foot}
            kind="main"
            disabled={!font || isLost || wanted !== undefined || busy !== undefined}
            onClick={() => void use()}
          >
            {busy ?? "Use it"}
          </Button>
        </>
      }
    >
      <div className={styles.both} data-over={isOver || undefined}>
        <div className={styles.from}>
          <Segments
            label="Where it is from"
            options={[
              ...(ofTheme ? [{ value: "theme" as const, title: "The theme" }] : []),
              { value: "mine", title: "Yours" },
              // Only the PC that runs Sidegrid asks Google for one.
              ...(isEditor ? [] : [{ value: "google" as const, title: "Google" }]),
            ]}
            value={from}
            onValue={(next) => {
              setFrom(next);
              setWanted(undefined);
              setWhy([]);
            }}
          />
          {from !== "theme" && (
            <Text
              type="search"
              aria-label="Search fonts"
              placeholder="Search"
              value={asked}
              onChange={({ target }) => ask(target.value)}
            />
          )}
          {from === "google" && (
            <div className={styles.filters}>
              <Choice
                aria-label="Kind"
                value={kind}
                options={[
                  { value: ANY, title: "Every kind" },
                  ...Object.entries(KINDS).map(([value, title]) => ({ value, title })),
                ]}
                onChange={({ target }) => setKind(target.value)}
              />
              <Choice
                aria-label="Letters"
                value={script}
                options={[{ value: ANY, title: "Any letters" }, ...scripts.map((one) => ({ value: one, title: one }))]}
                onChange={({ target }) => setScript(target.value)}
              />
            </div>
          )}
          <Rows
            key={`${from} ${asked} ${kind} ${script}`}
            label="Fonts"
            rows={rows[from]().filter((one) => isFound(one.title))}
            chosen={chosen}
            onChoose={onChoose}
            none={none}
          />
          {from === "mine" && (
            <div className={styles.add}>
              <Button icon="plus" disabled={busy !== undefined} onClick={() => input.current?.click()}>
                Add from this PC
              </Button>
              <small>WOFF2, TTF or OTF. You can drop it here too.</small>
              <input
                ref={input}
                hidden
                type="file"
                multiple
                aria-label="Font to add"
                accept=".woff2,.ttf,.otf"
                onChange={({ target }) => {
                  void bring(target.files ?? []);
                  target.value = "";
                }}
              />
            </div>
          )}
        </div>
        <div className={styles.beside}>
          {why.length > 0 && (
            <Note kind="alert">
              {why.map((words) => (
                <p key={words}>{words}</p>
              ))}
            </Note>
          )}
          {wanted ? (
            <div className={styles.facts}>
              <p className={styles.name}>{wanted.name}</p>
              <p>{`${KINDS[wanted.kind]}. ${weightsInWords(wanted.weights)}. ${wanted.scripts.join(", ")}.`}</p>
              <Note>
                <p>
                  It isn't on this PC yet. If you get it, Sidegrid asks Google for this one font, and keeps it if you
                  use it. Google sees the name of the font and its weights, the internet address you have, and that it
                  is Sidegrid that asks. Your displays never ask Google.
                </p>
              </Note>
              <Button ref={getter} icon="download" disabled={busy !== undefined} onClick={() => void get(wanted)}>
                {busy ?? "Get it from Google"}
              </Button>
            </div>
          ) : (
            <>
              <div className={styles.page}>{children(isLost ? undefined : font)}</div>
              {own && <Facts font={own} />}
              {isLost && (
                <Note kind="alert">
                  <p>The font that was chosen isn't in your library any more, so the theme's own is drawn.</p>
                </Note>
              )}
            </>
          )}
        </div>
      </div>
    </Dialog>
  );
}
