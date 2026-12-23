import { useCallback, useMemo } from "react";
import { arrange, headingOf } from "../../../engine/arrange.ts";
import { place } from "../../../engine/grid/place.ts";
import type { Look } from "../../../engine/values/readers.ts";
import type { Card, Setting, Widget } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import type { How, Made } from "../../files/document.ts";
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
import { type Editing, titleOf } from "../editing.ts";
import { Gone } from "../several/gone.tsx";
import { State } from "../several/state.tsx";
import { onCard, orNone, put } from "./changes.ts";
import { Connection, connectionsFor } from "./connection.tsx";
import { Dress } from "./dress.tsx";
import { useLooks } from "./looks.ts";
import styles from "./panel.module.css";
import { Parts, Values } from "./shown.tsx";
import { Touch } from "./touch.tsx";

/** Changes the card, wherever it is by then. Undefined: there is nothing left to change. `how.as` is what of it is typed or dragged. */
export type SetCard = (change: (card: Card) => Card | undefined, how?: How) => Made;

/** As long as a title can be. */
const LONGEST = 80;
const NONE: readonly never[] = [];

/** What the checker says is wrong with the card. It counts in the screen as it was sent. */
function wrongWith({ checked, findings }: Editing, card: string): string[] {
  const own = findings.filter(({ level, at }) => {
    const [, page, one] = /^pages\[(\d+)\]\.cards\[(\d+)\]/.exec(at) ?? [];
    return level === "error" && page !== undefined && checked.pages[Number(page)]?.cards[Number(one)]?.id === card;
  });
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
  const box = useMemo(
    () =>
      place(screen, page, screen.size, { widgets }).find((one) => one.card.id === id)?.box ?? { width: 0, height: 0 },
    [screen, page, widgets, id],
  );
  const chosen = card.settings as Chosen | undefined;
  const looks = useLooks(edit, card, widget);
  const drawnBy = settings.filter((setting) => isDrawn(setting, presets, chosen)).map((setting) => setting.id);
  const wrong = wrongWith(edit, id);
  const [, , across, down] = card.at;
  const cells = `${across} × ${down} cells`;
  const hasConnections =
    [connectionsFor(edit, card, widget), card.connection ?? [], card.connections ?? []].flat().length > 0;
  const common = { edit, card, widget, setCard };
  return (
    <FormProvider card={card} widget={widget} drawn={drawn} pages={screen.pages}>
      <Details
        title={titleOf(card, edit)}
        help={`widget:${card.widget}`}
        about={widget && card.title ? `${widget.title}, ${cells}` : cells}
        onClose={() => {
          // The panel goes, and the keys go on at the card.
          document.querySelector<HTMLElement>(`button[data-card="${CSS.escape(id)}"]`)?.focus();
          choose(undefined);
        }}
      >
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
        {widget ? (
          <Unknown ids={unknownIn(settings, chosen)} setCard={setCard} />
        ) : (
          <Group>
            <Gone edit={edit} widget={card.widget} />
          </Group>
        )}
        {looks.presets.length > 0 && (
          <Group title="Presets">
            <Pictures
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
          hidden={drawnBy}
          onChange={setSettings}
        >
          {hasConnections && <Connection {...common} />}
        </Form>
        <Group>
          <Heading {...common} box={box} />
          {widget && (
            <Button icon="edit" onClick={() => go("builder", ...card.widget.split("/"), edit.id, id)}>
              Change this widget
            </Button>
          )}
        </Group>
        <Touch {...common} />
        <Dress {...common} />
        <BehindCard {...common} />
        <Parts {...common} />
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
        <Button onClick={drop}>Take it away</Button>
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
  const back = (key: "title" | "icon") => () => setCard((now) => put(now, key, undefined));
  return (
    <>
      <Line isWide label="Title" onReset={title === undefined ? undefined : back("title")}>
        <Draft
          value={title ?? ""}
          placeholder={title === "" ? "None" : (usual ?? "None")}
          maxLength={LONGEST}
          wrong={(typed) => (typed === "" || typed.trim() ? undefined : "A title has more than spaces. Empty is none.")}
          // The last letter gone, it has none. The way back is behind the label.
          onValue={(next) => setCard((now) => put(now, "title", next), { as: "title", isTyped: true })}
        />
      </Line>
      <Line isWide label="Icon" onReset={icon === undefined ? undefined : back("icon")}>
        <IconChoice
          value={icon ?? ""}
          none="The widget's own"
          letters={title || widget?.title || ""}
          onValue={(next, isTyped) =>
            setCard((now) => put(now, "icon", next || undefined), { as: isTyped ? "icon" : undefined, isTyped })
          }
        />
      </Line>
    </>
  );
}
