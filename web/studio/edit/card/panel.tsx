import { type ComponentProps, useCallback, useMemo } from "react";
import { arrange, headingOf } from "../../../engine/arrange.ts";
import { namesIn } from "../../../engine/logic/condition.ts";
import type { Look } from "../../../engine/values/readers.ts";
import type { Card, Setting, Widget } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import { isHeld, NO_ADDRESS, NO_CHANGE, WEB_PAGE } from "../../editor.ts";
import type { How, Made } from "../../files/document.ts";
import { useFile } from "../../files/use.ts";
import { FormProvider, useFormAround, useRead } from "../../form/around.tsx";
import { Draft } from "../../form/draft.tsx";
import { Fold } from "../../form/fold.tsx";
import { Form } from "../../form/form.tsx";
import { Line } from "../../form/line.tsx";
import { Pictures } from "../../form/pictures.tsx";
import { type Chosen, GONE, isDrawn, unknownIn, wear } from "../../form/settings.ts";
import { go } from "../../frame/address.ts";
import { IconChoice } from "../../pick/icon/icon.tsx";
import { BehindCard } from "../background/behind-card.tsx";
import { type Editing, titleOf, wrongOn } from "../editing.ts";
import { boxOf } from "../pinned/items.ts";
import { Where } from "../pinned/where.tsx";
import { useUntitled } from "../place/untitled.ts";
import { Gone } from "../several/gone.tsx";
import { State } from "../several/state.tsx";
import { onCard, orNone, put } from "./changes.ts";
import { Connection, connectionsFor } from "./connection.tsx";
import { Dress } from "./dress.tsx";
import { useLooks } from "./looks.ts";
import { Opens } from "./opens.tsx";
import styles from "./panel.module.css";
import { Shape } from "./shape.tsx";
import { Parts, Values } from "./shown.tsx";
import { Touch } from "./touch.tsx";
import { When } from "./when.tsx";

/** Changes the card, wherever it is by then. Undefined: there is nothing left to change. `how.as` is what of it is typed or dragged. */
export type SetCard = (change: (card: Card) => Card | undefined, how?: How) => Made;

/** As long as a title can be. */
const LONGEST = 80;
const NONE: readonly never[] = [];

/** What the checker says is wrong with the card. */
export function wrongWith(edit: Editing, card: string): string[] {
  const own = wrongOn(edit).filter(({ id }) => id === card);
  const sentence = (words: string) => words && `${words.charAt(0).toUpperCase()}${words.slice(1)}.`;
  return [...new Set(own.map(({ problem, fix }) => `${sentence(problem)} ${sentence(fix)}`.trim()))];
}

/** Everything that can be chosen for a card: what its widget asks first, and then what every card has. */
export function CardPanel({ edit, card }: { edit: Editing; card: Card }) {
  const { file, around, drawn, screen, page, choose } = edit;
  const widget = around.widgets.get(card.widget)?.doc;
  const { settings = NONE as readonly Setting[], presets = NONE as readonly never[] } = widget ?? {};
  const { id } = card;
  const setCard = useCallback<SetCard>(
    (change, how) => file.change(onCard(id, change), { ...how, as: how?.as && `${id} ${how.as}` }),
    [file, id],
  );
  const setSettings = useCallback<Parameters<typeof Form>[0]["onChange"]>(
    (change, how) =>
      setCard(
        (now) => {
          const next = change(now.settings as Chosen | undefined);
          return next === GONE ? undefined : put(now, "settings", next);
        },
        { ...how, as: how.as && `set ${how.as}` },
      ),
    [setCard],
  );
  const { widgets } = drawn.own;
  const box = useMemo(() => boxOf(screen, page, widgets, id) ?? { width: 0, height: 0 }, [screen, page, widgets, id]);
  const chosen = card.settings as Chosen | undefined;
  const looks = useLooks(edit, card, widget);
  const drawnBy = settings.filter((setting) => isDrawn(setting, presets, chosen)).map((setting) => setting.id);
  const wrong = wrongWith(edit, id);
  const [, , across, down] = card.at;
  const cells = across > 0 ? `${across} × ${down} cells` : "Pinned";
  const hasConnections =
    [connectionsFor(edit, card, widget), card.connection ?? [], card.connections ?? []].flat().length > 0;
  const common = { edit, card, widget, setCard };
  const held = isHeld(widget);
  const { doc: rules } = useFile("settings");
  // Keeping somebody signed in is only offered where a site was allowed: there is no way yet to do that here.
  const canKeep = card.widget !== WEB_PAGE || rules?.safety?.sites !== undefined;
  const close = () => {
    // The panel goes, and the keys go on at the card.
    document.querySelector<HTMLElement>(`button[data-card="${CSS.escape(id)}"]`)?.focus();
    choose(undefined);
  };
  const about = widget && card.title ? `${widget.title}, ${cells}` : cells;
  if (held && card.widget !== WEB_PAGE)
    return (
      <Details title={titleOf(card, edit)} help={`widget:${card.widget}`} about={about} onClose={close}>
        <Group>
          <Note>
            <p>{NO_CHANGE}</p>
            <p>Move or remove this card.</p>
          </Note>
        </Group>
      </Details>
    );
  return (
    <FormProvider card={card} widget={widget} drawn={drawn} pages={screen.pages} isCard>
      <Details title={titleOf(card, edit)} help={`widget:${card.widget}`} about={about} onClose={close}>
        {wrong.length > 0 && (
          <div className={styles.wrong}>
            <Note kind="alert">
              {wrong.map((words) => (
                <p key={words}>{words}</p>
              ))}
            </Note>
          </div>
        )}
        <State edit={edit} card={card} />
        {edit.isLayer && <Where edit={edit} id={id} />}
        {widget ? (
          <Unknown ids={unknownIn(settings, chosen)} setCard={setCard} />
        ) : (
          <Group>
            <Gone edit={edit} widget={card.widget} />
          </Group>
        )}
        {looks.presets.length > 0 && (
          <Group title="Presets">
            <Presets
              widget={widget}
              known={drawn.known}
              label="Presets"
              name={`mine/${edit.id}`}
              options={looks.presets}
              value={looks.worn}
              onValue={(to) => {
                const preset = presets.find((one: { id: string }) => one.id === to);
                setCard((now) => put(now, "settings", wear(settings, presets, preset, now.settings as Chosen)));
              }}
            />
          </Group>
        )}
        <Form
          title="Settings"
          id="card.settings"
          settings={settings}
          chosen={chosen}
          hidden={[...drawnBy, ...(held ? ["url"] : []), ...(canKeep ? [] : ["keep"])]}
          onChange={setSettings}
        >
          {held && (
            <Note>
              <p>{NO_ADDRESS}</p>
            </Note>
          )}
          {hasConnections && <Connection {...common} />}
        </Form>
        <Group>
          <Heading {...common} box={box} />
          {widget && !held && (
            <Button
              icon="edit"
              // It knows the cards of pages only.
              onClick={() => go("builder", ...card.widget.split("/"), ...(edit.isLayer ? [] : [edit.id, id]))}
            >
              Edit widget
            </Button>
          )}
        </Group>
        <Opens {...common} />
        <Touch {...common} />
        {!edit.isLayer && <When card={card} setCard={setCard} />}
        <Dress {...common} />
        <Shape {...common} box={box} />
        <BehindCard {...common} />
        <Parts {...common} box={box} />
        <Values {...common} box={box} />
        {looks.layouts.length > 0 && (
          <Fold id="card.layout" title="Arrangement" changed={card.layout === undefined ? 0 : 1}>
            <Pictures
              label="Arrangement"
              name={`mine/${edit.id}`}
              options={looks.layouts}
              value={card.layout ?? ""}
              onValue={(to) => setCard((now) => put(now, "layout", to || undefined))}
            />
          </Fold>
        )}
      </Details>
    </FormProvider>
  );
}

const isNothing = (value: unknown) =>
  value === undefined || value === null || value === "" || value === false || (Array.isArray(value) && !value.length);

/** Its presets, with the values of now. While the widget has nothing to show they would all look the same, so then the values are made up. */
function Presets({ widget, ...props }: ComponentProps<typeof Pictures> & { widget: Widget | undefined }) {
  const { names } = useFormAround();
  const needs = widget?.needs;
  const read = useCallback(
    (look: Look) =>
      needs !== undefined && namesIn(needs).every((name) => isNothing(names.get(names.whole(name)(look), look))),
    [needs, names],
  );
  const isEmpty = useRead(read);
  return (
    <>
      <Pictures {...props} known={isEmpty ? props.known : undefined} />
      {isEmpty && <p className={styles.example}>Sample data</p>}
    </>
  );
}

/** What was chosen and the widget doesn't ask for: of another version of it. It is kept, and only the user takes it away. */
function Unknown({ ids, setCard }: { ids: string[]; setCard: SetCard }) {
  if (ids.length === 0) return null;
  const drop = () =>
    setCard((now) => {
      const rest = Object.entries(now.settings ?? {}).filter(([id]) => !ids.includes(id));
      return put(now, "settings", orNone(Object.fromEntries(rest)));
    });
  return (
    <Group>
      <Note>
        <p>{`This widget doesn't know ${ids.map((id) => `“${id}”`).join(", ")}. It can be of another version, and is kept.`}</p>
        <Button onClick={drop}>Remove</Button>
      </Note>
    </Group>
  );
}

interface HeadingProps {
  card: Card;
  widget: Widget | undefined;
  setCard: SetCard;
  box: { width: number; height: number };
}

/** What stands in its title line when the card says nothing itself. Undefined: it has no such line until the card gives it one. */
function useOwnTitle({ card, widget, box: { width, height } }: Omit<HeadingProps, "setCard">): string | undefined {
  const { names } = useFormAround();
  const read = useCallback(
    (look: Look) => {
      // What a script shows is only known on the card itself.
      if (!widget || widget.script) return widget?.title;
      const own = arrange(widget, card, { width, height }, names, look);
      const heading = own && headingOf(own.spec);
      return heading && (names.whole(heading.heading)(look) || widget.title);
    },
    [card, widget, width, height, names],
  );
  return useRead(read);
}

function Heading({ card, widget, setCard, box }: HeadingProps) {
  const usual = useOwnTitle({ card, widget, box });
  const { title, icon } = card;
  const isUntitled = useUntitled(card.id) && Boolean(title);
  const back = (key: "title" | "icon") => () => setCard((now) => put(now, key, undefined));
  return (
    <>
      <Line
        isWide
        label="Title"
        hint={isUntitled ? "Hidden because the card is too small." : undefined}
        onReset={title === undefined ? undefined : back("title")}
      >
        <Draft
          value={title ?? ""}
          placeholder={title === "" ? "None" : (usual ?? "None")}
          maxLength={LONGEST}
          wrong={(typed) =>
            typed === "" || typed.trim() ? undefined : "Enter a title or clear the field. Spaces alone aren't valid."
          }
          // The last letter gone, it has none. The way back is behind the label.
          onValue={(next) => setCard((now) => put(now, "title", next), { as: "title", isTyped: true })}
        />
      </Line>
      <Line isWide label="Icon" onReset={icon === undefined ? undefined : back("icon")}>
        <IconChoice
          value={icon ?? ""}
          none="Widget default"
          letters={title || widget?.title || ""}
          onValue={(next, isTyped) =>
            setCard((now) => put(now, "icon", next || undefined), { as: isTyped ? "icon" : undefined, isTyped })
          }
        />
      </Line>
    </>
  );
}
