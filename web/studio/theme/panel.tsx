import { useMemo } from "react";
import type { Box, Card, Theme, WireDisplay } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Note } from "../../ui/note.tsx";
import { Segments } from "../../ui/segments.tsx";
import { Switch } from "../../ui/switch.tsx";
import { useMistake } from "../draw/worn.ts";
import { isEditor } from "../editor.ts";
import { FormProvider } from "../form/around.tsx";
import { Fold } from "../form/fold.tsx";
import { Form } from "../form/form.tsx";
import { Line } from "../form/line.tsx";
import { type Chosen, GONE, unknownIn } from "../form/settings.ts";
import { inWords } from "../form/words.ts";
import { useDisplays } from "../frame/displays.ts";
import { say } from "../frame/messages.tsx";
import { countOf, dropAll, dropWaiting, effectsOf, setEffect, setOrnament, waitsIn } from "./changes.ts";
import { type Choice as Chose, listed, othersWith, paletteOf, settingsOf, wearersOf } from "./choice.ts";
import { Colors } from "./colors.tsx";
import type { Theming } from "./editing.ts";
import { ScreenFont, ThemeFont } from "./font.tsx";
import { Palettes } from "./palettes.tsx";
import styles from "./panel.module.css";
import { isPart, PARTS, type PartName } from "./parts.ts";

interface Props {
  theming: Theming;
  onWhere: (where: Theming["where"]) => void;
  onPart: (part: PartName) => void;
  onAsk: (what: "copy" | "others" | "agent") => void;
}

/** What can be chosen for a theme: first where it is and how it comes, and then what the user changes in it. */
export function Panel(props: Props) {
  const { theming, onWhere, onAsk } = props;
  const { screen, page, choice, isTried, where, title, theme, around, why, isLost, changes } = theming;
  const others = othersWith(screen, page.id);
  const name = choice.use;
  const from = name.startsWith("mine/") ? "Yours" : name.startsWith("sidegrid/") ? "Of Sidegrid" : name.split("/")[0];
  return (
    <Details title={title} about={isTried ? `${from}, only tried` : from}>
      <Group>
        <Line label="Is for">
          <Segments
            options={[
              { value: "screen", title: "Whole screen" },
              { value: "page", title: "This page" },
            ]}
            value={where}
            onValue={onWhere}
          />
        </Line>
        {where === "screen" && others.length > 0 && (
          <small className={styles.about}>
            {others.length === 1
              ? `The page ${others[0]} has a theme of its own, and keeps it.`
              : `The pages ${listed(others)} have a theme of their own, and keep it.`}
          </small>
        )}
        {!theme && (
          <Note kind="alert">
            {around.themes.has(name) ? <Mistake name={name} title={title} /> : <Gone theming={theming} />}
          </Note>
        )}
        {theme && why && (
          <Note kind="alert">
            <p>{`${title} can't be worn as it is, so the page is drawn in Classic. ${why}`}</p>
          </Note>
        )}
        {theme && isLost && (
          <Note kind="alert">
            <p>{`The file with your changes to ${title} can't be read, so it is drawn without them. It is left as it is.`}</p>
          </Note>
        )}
      </Group>
      {theme && <Coming theming={theming} theme={theme} />}
      {theming.dropBack && (
        <Group>
          <Note>
            <p>The background you chose hides that of the theme, and doesn't go with these colours.</p>
            <Button onClick={theming.dropBack}>Use the theme's background</Button>
          </Note>
        </Group>
      )}
      {theme && isTried && (
        <Group>
          <Note>
            <p>Keep it first, and then you can change its colours, boxes and effects.</p>
          </Note>
        </Group>
      )}
      {theme && !isTried && <Changes {...props} theme={theme} />}
      {theme && !isTried && <ScreenFont theming={theming} />}
      {theme && !isTried && (
        <Group>
          <Buttons>
            <Button disabled={!changes} onClick={() => onAsk("copy")}>
              Save as theme
            </Button>
            <Button onClick={() => onAsk("others")}>Put on other screens</Button>
            {name.startsWith("mine/") && !isEditor && (
              <Button onClick={() => onAsk("agent")}>Go on with an agent</Button>
            )}
          </Buttons>
        </Group>
      )}
      {theme && <Files theming={theming} />}
    </Details>
  );
}

function Gone({ theming: { choice, title, drawn } }: { theming: Theming }) {
  const [from = "", id] = choice.use.split("/");
  const why =
    from === "mine"
      ? `${title} isn't there any more. It was deleted, or its folder “${id}” has another name now.`
      : drawn.own.lacks?.[from]
        ? `${title} isn't there now, because its package ${from} is missing or can't be used.${isEditor ? "" : " Marketplace says more about it."}`
        : `${title} isn't there any more: ${from === "sidegrid" ? "Sidegrid" : `its package ${from}`} no longer has it.`;
  return (
    <>
      <p>{why}</p>
      <p>
        The page is drawn in Classic meanwhile, here and on the displays. Choose another theme from the list. Or bring
        this one back, and it is worn again with what you chose for it.
      </p>
    </>
  );
}

function Mistake({ name, title }: { name: string; title: string }) {
  const mistake = useMistake(name);
  return (
    <p>{`${title} can't be used now, so the page is drawn in Classic. ${mistake ? `Its file has a mistake: ${mistake}.` : "Another program has its file."}`}</p>
  );
}

/** A form stands on a card, and the options of a theme are on none. */
const NO_CARD: Card = { id: "theme", widget: "", at: [0, 0, 1, 1] };

/** The palette and the options: they are in the screen, and not in the theme. */
function Coming({ theming, theme }: { theming: Theming; theme: Theme }) {
  const { choice, drawn, changes, setChoice, worn } = theming;
  const { palette, options } = choice;
  const settings = useMemo(() => settingsOf(theme, paletteOf(theme, palette)), [theme, palette]);
  const hidden = new Set(theme.options?.flatMap(({ id, hidden }) => (hidden ? [id] : [])));
  const unknown = unknownIn(settings, options);
  const isLost = palette !== undefined && palette !== theme.palette && !paletteOf(theme, palette);
  // The engine says the same of these two, and here there is a way to put it right.
  const wrong = (worn?.whole.said ?? []).filter((line) => !/^(There is no palette|The theme has no option)/.test(line));
  const without = (choice: Chose): Chose => {
    const rest = Object.entries(choice.options ?? {}).filter(([id]) => !unknown.includes(id));
    return { ...choice, palette: isLost ? undefined : choice.palette, options: Object.fromEntries(rest) };
  };
  return (
    <FormProvider card={NO_CARD} widget={undefined} drawn={drawn}>
      {(isLost || unknown.length > 0) && (
        <Group>
          <Note>
            <p>
              {`This theme no longer has ${listed([
                ...(isLost ? [`the palette “${inWords(palette)}”`] : []),
                ...unknown.map((id) => `the option “${inWords(id)}”`),
              ])}. What you chose is kept, in case it comes back. Until then the page is drawn as the theme comes, here and on the displays.`}
            </p>
            <Button onClick={() => setChoice(without)}>Take it away</Button>
          </Note>
        </Group>
      )}
      {wrong.length > 0 && (
        <Group>
          <Note kind="alert">
            <p>Not all of this theme is as it says:</p>
            <ul className={styles.wrong}>
              {wrong.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          </Note>
        </Group>
      )}
      {(theme.palettes?.length ?? 0) > 0 && (
        <Group title="Palette">
          <Palettes
            theme={theme}
            changes={changes}
            value={palette}
            onValue={(to) => setChoice((now) => ({ ...now, palette: to }))}
          />
        </Group>
      )}
      <Form
        title="Options"
        id="theme.options"
        settings={settings.filter(({ id }) => !hidden.has(id))}
        chosen={options}
        onChange={(change, how) => {
          setChoice(
            (now) => {
              const next = change(now.options as Chosen | undefined);
              return next === GONE ? now : { ...now, options: next as Chose["options"] };
            },
            { ...how, as: how.as && `option ${how.as}` },
          );
          return undefined;
        }}
      />
    </FormProvider>
  );
}

/** Where else a theme is, so that what is changed in it is no surprise there: the user's own screens, and what else a display shows. */
function whereElse({ id, screen, page, choice, around, where }: Theming, displays: readonly WireDisplay[]): string {
  const own = [...around.screens.values()].flatMap(({ name, doc }) =>
    name.startsWith("mine/") && doc
      ? [{ id: name.slice("mine/".length), screen: name === `mine/${id}` ? screen : doc }]
      : [],
  );
  const all = wearersOf(choice.use, own);
  const here = all.find((one) => one.id === id);
  const more = here && !here.isWhole ? here.pages.filter((title) => title !== page.title) : [];
  const shown = displays.flatMap(({ title, screen: name }) => {
    const doc = name?.startsWith("mine/") ? undefined : around.screens.get(name ?? "")?.doc;
    return doc ? wearersOf(choice.use, [{ id: title, screen: doc }]) : [];
  });
  const words = [
    ...(where === "page" && here?.isWhole ? ["the rest of this screen"] : []),
    ...more.map((title) => `the page ${title}`),
    ...all.flatMap((one) => (one.id === id ? [] : [one.isWhole ? one.title : `${one.title} (${listed(one.pages)})`])),
    ...shown.map((one) => `the display ${one.id}${one.isWhole ? "" : ` (${listed(one.pages)})`}`),
  ];
  return listed(words);
}

const READY: Record<string, string> = {
  scanlines: "Scan lines",
  vignette: "Dark edges",
  grain: "Grain",
  glitch: "Glitch",
  flicker: "Flicker",
};

/** The ornaments of a theme, by the part they are on: `card/caption`. Those that are hidden too, which are only in the theme as it is written. */
function ornamentsOf({ theme, whole }: NonNullable<Theming["worn"]>): string[] {
  const found = new Set<string>();
  const boxes = theme.boxes ?? {};
  for (const [key, style] of Object.entries(theme.styles ?? {})) {
    const [part] = key.split(":");
    const box: Box | undefined = style.box;
    const decor = box?.decor ?? (box?.use === undefined ? undefined : boxes[box.use]?.decor);
    for (const { name } of decor ?? []) if (name) found.add(`${part}/${name}`);
  }
  for (const [key, { box }] of whole.styles)
    for (const { name } of box?.decor ?? []) if (name) found.add(`${key.split(":")[0]}/${name}`);
  return [...found];
}

function Changes({ theming, theme, onPart }: Props & { theme: Theme }) {
  const { title, changes, worn, setChanges } = theming;
  const displays = useDisplays();
  const waits = useMemo(() => (changes ? waitsIn(changes, theme) : []), [changes, theme]);
  if (!changes || !worn) return null;
  const count = countOf(changes);
  const isKnown = Array.isArray(displays);
  const elsewhere = whereElse(theming, isKnown ? displays : []);
  const effects = effectsOf(theme);
  const off: "all" | readonly string[] = changes.effects?.off ?? [];
  const isOff = (name: string) => off === "all" || off.includes(name);
  const hidden: readonly string[] = changes.hide ?? [];
  const isHidden = (name: string) => hidden.includes(name);
  const ornaments = ornamentsOf(worn);
  const styled = Object.keys(changes.styles ?? {});
  return (
    <>
      <Group title="Your changes">
        <p className={styles.about}>
          {elsewhere
            ? `What you change below belongs to ${title}. It is seen on ${elsewhere} too. To have it only here, save it as a theme of your own.`
            : `What you change below belongs to ${title}, and is on every screen that wears it.${isKnown ? " That is only this one now." : ""}`}
        </p>
        {waits.length > 0 && (
          <Note>
            <p>
              {`${title} no longer has ${listed(waits.map(({ what }) => what))}. What you changed there is kept, and holds again when it is back.`}
            </p>
            <Button onClick={() => setChanges(dropWaiting(waits))}>Take it away</Button>
          </Note>
        )}
        <Line isWide label="One part" hint="Or click it on the page.">
          <Choice
            value=""
            options={[
              { value: "", title: "Choose a part" },
              ...Object.entries(PARTS).map(([value, { title: name }]) => ({
                value,
                title: styled.includes(value) ? `${name}, changed` : name,
              })),
            ]}
            onChange={({ target }) => isPart(target.value) && onPart(target.value)}
          />
        </Line>
        <ThemeFont theming={theming} />
      </Group>
      <Colors theming={theming} />
      {effects.length > 0 && (
        <Fold id="theme.effects" title="Effects" changed={effects.filter(isOff).length}>
          {effects.map((name) => (
            <Line key={name} label={READY[name] ?? name}>
              <Switch
                checked={!isOff(name)}
                onChange={({ target }) => setChanges(setEffect(name, target.checked, effects))}
              />
            </Line>
          ))}
        </Fold>
      )}
      {ornaments.length > 0 && (
        <Fold id="theme.ornaments" title="Ornaments" changed={ornaments.filter((one) => isHidden(one)).length}>
          {ornaments.map((one) => {
            const [part = "", name = ""] = one.split("/");
            const on = part === "card" ? "" : ` (${(isPart(part) && PARTS[part]?.title) || inWords(part)})`;
            return (
              <Line key={one} label={`${inWords(name)}${on}`}>
                <Switch
                  checked={!isHidden(one)}
                  onChange={({ target }) => setChanges(setOrnament(one, target.checked))}
                />
              </Line>
            );
          })}
        </Fold>
      )}
      {count > 0 && (
        <Group>
          <Buttons>
            <Button
              icon="undo"
              onClick={() => {
                setChanges(dropAll);
                say(`${title} is as it comes again. Ctrl+Z brings your changes back.`);
              }}
            >
              {count === 1 ? "Take your change back" : `Take all ${count} changes back`}
            </Button>
          </Buttons>
        </Group>
      )}
    </>
  );
}

/** What of a theme can only be changed as a file. */
function Files({ theming: { around, choice } }: { theming: Theming }) {
  const files = around.themes.get(choice.use)?.files ?? [];
  if (files.length === 0) return null;
  return (
    <Fold id="theme.files" title="Its files">
      <ul className={styles.files}>
        {files.map(({ name }) => (
          <li key={name}>{name}</li>
        ))}
      </ul>
      <small className={styles.about}>Drawings, scripts and the theme's own fonts can't be changed here.</small>
    </Fold>
  );
}
