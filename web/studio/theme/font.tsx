// The fonts of the page: that of one part, that of all text in a theme, and that of the screen alone.
import { type CSSProperties, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Screen, Theme, ThemeChanges } from "../../formats/types.ts";
import { Group } from "../../ui/details.tsx";
import { Drawing } from "../draw/drawing.tsx";
import { sourceOf } from "../draw/source.ts";
import type { Change } from "../files/document.ts";
import { put } from "../files/fields.ts";
import { Line } from "../form/line.tsx";
import { inWords } from "../form/words.ts";
import { FontButton } from "../pick/font/button.tsx";
import { FontDialog, type OfTheme } from "../pick/font/dialog.tsx";
import { MINE } from "../pick/font/mine.ts";
import { noChanges, setStyle } from "./changes.ts";
import type { Theming } from "./editing.ts";
import styles from "./font.module.css";

/** What a font can be for. */
type For = { part: string } | "theme" | "screen";

const changed = (of: For, font: string | undefined): Change<ThemeChanges> =>
  typeof of === "object"
    ? setStyle(of.part, "text", "font", font)
    : (doc) => put(doc, "font", font?.slice(MINE.length));
const onScreen =
  (font: string | undefined): Change<Screen> =>
  (doc) =>
    put(doc, "font", font?.slice(MINE.length));

/** The fonts of the theme by its own names, with the usual one first. */
function fontsOf(theme: Theme, use: string, version: string | undefined): OfTheme[] {
  const names = [...new Set(["body", ...(theme.fonts ?? []).map(({ name }) => name), "mono"])];
  const { themeFile } = sourceOf("mine");
  return names.map((name) => {
    const files = (theme.fonts ?? []).filter((one) => one.name === name);
    const font = `sample ${use} ${version} ${name}`;
    const faces = async () =>
      files.map(({ file, weight, slant }) => ({
        ...{ key: `${font} ${file} ${weight} ${slant}`, font, weight, slant },
        read: () => themeFile({ use, version }, `fonts/${file}`),
      }));
    const title = name === "body" ? "The usual one" : name === "mono" ? "Every letter equally wide" : inWords(name);
    return { id: name, title, letters: files.length > 0 ? { key: font, faces } : undefined };
  });
}

/** The page as it would be in this font. It is only here. */
function Page({ theming, of, font }: { theming: Theming; of: For; font: string | undefined }) {
  const { drawn, page, id, choice } = theming;
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const node = box.current as HTMLDivElement;
    const observer = new ResizeObserver(() => setWidth(node.clientWidth));
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `of` is made anew each time, and is the same as long as the dialog is there.
  const shown = useMemo(() => {
    const { own } = drawn;
    if (!own.screen) return drawn;
    if (of === "screen") return { ...drawn, own: { ...own, screen: onScreen(font)(own.screen) ?? own.screen } };
    const before = (own.changes as Record<string, ThemeChanges>)[choice.use] ?? noChanges(choice.use);
    const after = changed(of, font)(before) ?? before;
    return { ...drawn, own: { ...own, changes: { ...own.changes, [choice.use]: after } } };
  }, [drawn, font, choice.use]);
  const size = drawn.own.screen?.size ?? { width: 1, height: 1 };
  const style = { aspectRatio: `${size.width} / ${size.height}`, "--k": width / size.width } as CSSProperties;
  return (
    <div ref={box} className={styles.page} style={style} role="img" aria-label={`${page.title} in this font`}>
      {width > 0 && <Drawing name={`mine/${id}`} drawn={shown} page={page.id} />}
    </div>
  );
}

interface Props {
  theming: Theming;
  of: For;
  label: string;
  title: string;
  hint?: string;
  value: string | undefined;
  none: string;
  onFont: (font: string | undefined) => void;
}

function FontLine({ theming, of, label, title, hint, value, none, onFont }: Props) {
  const { worn, choice, drawn } = theming;
  const version = drawn.own.themes[choice.use];
  const isPart = typeof of === "object";
  const ofTheme = useMemo(
    () => (isPart && worn ? fontsOf(worn.theme, choice.use, version) : undefined),
    [isPart, worn, choice.use, version],
  );
  return (
    <Line isWide label={label} hint={hint} onReset={value === undefined ? undefined : () => onFont(undefined)}>
      <FontButton
        value={value}
        ofTheme={ofTheme}
        none={none}
        opens={(close) => (
          <FontDialog title={title} value={value} ofTheme={ofTheme} onUse={onFont} onClose={close}>
            {(font) => <Page theming={theming} of={of} font={font} />}
          </FontDialog>
        )}
      />
    </Line>
  );
}

/** That of a part, wherever the theme is worn. */
export function PartFont({ theming, part, title }: { theming: Theming; part: string; title: string }) {
  const { changes, setChanges } = theming;
  const of = { part };
  return (
    <FontLine
      {...{ theming, of }}
      label="Font"
      title={`Font of ${title.toLowerCase()}`}
      value={changes?.styles?.[part]?.text?.font}
      none="As the theme"
      onFont={(font) => setChanges(changed(of, font))}
    />
  );
}

const named = (font: string | undefined) => (font === undefined ? undefined : `${MINE}${font}`);

/** That of all text the theme has. */
export function ThemeFont({ theming }: { theming: Theming }) {
  const { changes, setChanges, screen, title } = theming;
  return (
    <FontLine
      {...{ theming, of: "theme" }}
      label="Font of all text"
      title={`Font of all text in ${title}`}
      hint={screen.font === undefined ? undefined : "This screen has a font of its own, so it isn't seen here."}
      value={named(changes?.font)}
      none="As the theme"
      onFont={(font) => setChanges(changed("theme", font))}
    />
  );
}

/** That of this screen alone, whatever it wears. */
export function ScreenFont({ theming }: { theming: Theming }) {
  const { screen, setScreen } = theming;
  return (
    <Group title="Only this screen">
      <FontLine
        {...{ theming, of: "screen" }}
        label="Font of all text"
        title={`Font of all text on ${screen.title}`}
        hint="On every page of it, in every theme. A part you gave a font of its own keeps that."
        value={named(screen.font)}
        none="As the theme"
        onFont={(font) => setScreen(onScreen(font))}
      />
    </Group>
  );
}
