import { useState } from "react";
import type { Alert } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { type Around, useAround } from "../../draw/around.ts";
import { titleIn } from "../../draw/arrange/notes.tsx";
import type { How } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { MINE } from "../../files/names.ts";
import { Line } from "../../form/line.tsx";
import { useDisplays } from "../../frame/displays.ts";
import styles from "./alerts.module.css";
import { type OnAlert, setBack, setCards, setPage, setScreens } from "./changes.ts";
import { Ticks } from "./ticks.tsx";

/** As long as an alert can wait before it comes again, in seconds. */
export const LONGEST = 86_400;

const listed = new Intl.ListFormat("en", { type: "conjunction" });

interface Props {
  alert: Alert;
  onChange: (change: OnAlert, how?: How) => void;
}

/** The user's own screens, and others that a display shows or that the alert names. */
function useScreens({ screens, go }: Alert) {
  const all = useAround()?.screens;
  const displays = useDisplays();
  const shown = Array.isArray(displays) ? displays.map(({ screen }) => screen) : [];
  const named = new Set([...(screens ?? []), ...shown, go?.screen]);
  return [...(all?.values() ?? [])].flatMap(({ name, doc }) =>
    doc && !doc.template && (name.startsWith(MINE) || named.has(name)) ? [{ id: name, title: doc.title, doc }] : [],
  );
}

/** Which displays it comes on now: all it says can be read there. */
export function Readers({ alert: { screens } }: { alert: Alert }) {
  const displays = useDisplays();
  if (!Array.isArray(displays)) return null;
  const isFor = (screen: string | undefined) =>
    screen !== undefined && (!screens || (screens as string[]).includes(screen));
  const all = displays.filter((one) => isFor(one.screen));
  const [on, off] = [true, false].map((is) => all.filter((one) => one.connections > 0 === is).map((one) => one.title));
  const words = [
    on?.length
      ? `Whoever sees ${listed.format(on)} can read it.`
      : "No display that is on shows one of its screens, so nobody sees it now.",
    off?.length ? `When it is on, ${listed.format(off)} too.` : "",
  ];
  return <p className={styles.readers}>{words.join(" ")}</p>;
}

const pageOf = (page: string, screen?: string) => JSON.stringify([page, screen]);

function PageField({ alert, onChange }: Props) {
  const { go, screens } = alert;
  const all = useScreens(alert);
  const its = all.filter(({ id }) => !screens || (screens as string[]).includes(id));
  // By its id a page is that of the screen that is shown, whichever has one.
  const pages = new Map(its.flatMap(({ doc }) => doc.pages.map((page) => [page.id, page.title ?? page.id])));
  const options = [
    { value: "", title: "None: it stays where it is" },
    ...[...pages].map(([id, title]) => ({ value: pageOf(id), title: `${title}, on a screen that has it` })),
    ...all.flatMap(({ id, title, doc }) =>
      doc.pages.map((page) => ({ value: pageOf(page.id, id), title: `${page.title ?? page.id} of ${title}, on any` })),
    ),
  ];
  const value = go ? pageOf(go.page, go.screen) : "";
  if (go && !options.some((one) => one.value === value))
    options.push({ value, title: `“${go.page}”, which isn't there now` });
  return (
    <>
      <Line isTall label="Page the display goes to" onReset={go && (() => onChange(setPage(undefined)))}>
        <Choice
          options={options}
          value={value}
          onChange={({ target }) => {
            const [page, screen] = target.value ? (JSON.parse(target.value) as [string, string | null]) : [];
            onChange(setPage(page === undefined ? undefined : { page, screen: screen ?? undefined }));
          }}
        />
      </Line>
      {go && (
        <Line label="Goes back when it is over or seen">
          <Switch checked={go.back === true} onChange={({ target }) => onChange(setBack(target.checked))} />
        </Line>
      )}
    </>
  );
}

const cardsIn = (screens: ReturnType<typeof useScreens>, widgets: Around["widgets"]) => {
  const docs = Object.fromEntries([...widgets].flatMap(([name, { doc }]) => (doc ? [[name, doc]] : [])));
  const all = new Map<string, { id: string; title: string; about: string }>();
  for (const { title, doc } of screens)
    for (const page of doc.pages)
      for (const card of page.cards)
        if (!all.has(card.id))
          all.set(card.id, { id: card.id, title: titleIn(docs, card), about: `${page.title ?? page.id}, ${title}` });
  return [...all.values()];
};

function CardsField({ alert, onChange }: Props) {
  const { highlight, screens, notice } = alert;
  const around = useAround();
  const all = useScreens(alert).filter(({ id }) => !screens || (screens as string[]).includes(id));
  const [isChoosing, setChoosing] = useState(false);
  const chosen = Array.isArray(highlight) ? highlight : [];
  const value = isChoosing || chosen.length > 0 ? "these" : (highlight ?? "none");
  return (
    <Line
      isTall
      label="Cards that light up"
      onReset={
        highlight &&
        (() => {
          setChoosing(false);
          onChange(setCards(undefined));
        })
      }
    >
      <div className={styles.fields}>
        <Segments
          options={[
            { value: "none", title: "None" },
            ...(notice ? [] : [{ value: "auto", title: "Those with its value" }]),
            { value: "these", title: "These" },
          ]}
          value={value as string}
          onValue={(next) => {
            setChoosing(next === "these");
            // Until one is chosen nothing is another.
            if (next !== "these") onChange(setCards(next === "auto" ? "auto" : undefined));
          }}
        />
        {value === "these" && around && (
          <Ticks
            label="Cards"
            items={cardsIn(all, around.widgets)}
            chosen={chosen}
            onChange={(next) => {
              setChoosing(true);
              onChange(setCards(next));
            }}
          />
        )}
      </div>
    </Line>
  );
}

function ScreensField({ alert, onChange }: Props) {
  const { screens } = alert;
  const all = useScreens(alert);
  return (
    <Line isTall label="On which screens" onReset={screens && (() => onChange(setScreens([])))}>
      <div className={styles.fields}>
        <Segments
          options={[
            { value: "all", title: "All" },
            { value: "these", title: "Only these", off: all.length === 0 && !screens },
          ]}
          value={screens ? "these" : "all"}
          onValue={(next) => onChange(setScreens(next === "all" ? [] : all.map(({ id }) => id)))}
        />
        {screens && (
          <Ticks
            keepsOne
            label="Screens"
            items={all}
            chosen={screens}
            onChange={(next) => onChange(setScreens(next))}
          />
        )}
      </div>
    </Line>
  );
}

/** How many of those under More are set. */
export const setIn = ({ again, screens, go, highlight }: Alert) =>
  [again, screens, go, highlight].filter((one) => one !== undefined).length;

/** What nobody needs in the first minute. */
export function MoreFields({ alert, onChange }: Props) {
  const { again } = alert;
  return (
    <>
      <Line
        label="Doesn't come again for, in seconds"
        hint="Counted from when it is over."
        onReset={again === undefined ? undefined : () => onChange((now) => put(now, "again", undefined))}
      >
        <NumberField
          value={again ?? 0}
          min={0}
          max={LONGEST}
          onValue={(next) => next !== undefined && onChange((now) => put(now, "again", next), { as: "again" })}
        />
      </Line>
      <ScreensField {...{ alert, onChange }} />
      <PageField {...{ alert, onChange }} />
      <CardsField {...{ alert, onChange }} />
    </>
  );
}
