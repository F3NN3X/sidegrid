import { type FormEvent, useMemo, useState } from "react";
import { Button, Buttons } from "../../ui/button.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import { oneCard, wornOn } from "../draw/one.ts";
import { lastOpen, ownOf } from "../draw/own.ts";
import { Small } from "../draw/small.tsx";
import { IS_AWAY, useOnItsWay } from "../files/on-its-way.ts";
import { makeNew } from "../files/own.ts";
import { LONGEST, MINE } from "../files/whole.ts";
import { go } from "../frame/address.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import styles from "./new.module.css";
import { begun, STARTS, type Start } from "./starts.ts";

const USUAL = "New widget";
const PLAIN = { theme: "sidegrid/classic" };
const SAMPLE = "mine/start";
/** Of the pictures, in px. */
const [WIDE, HIGH] = [280, 200];

/** A widget from nothing: its name, and what it begins as. Nothing is written before it is made. */
export function NewWidget({ around }: { around: Around | undefined }) {
  return (
    <>
      <Top title="New widget" />
      <Layout>{around ? <Starts around={around} /> : <Waiting />}</Layout>
    </>
  );
}

function Starts({ around }: { around: Around }) {
  const { known, can, screens } = around;
  const [typed, setTyped] = useState("");
  const [chosen, choose] = useState<Start["id"]>("value");
  const [why, setWhy] = useState<string>();
  const { isBusy, isAway, isHeld, isOpen, begin, onAway, end } = useOnItsWay();
  const wearer = useMemo(() => lastOpen(ownOf(around))?.[0], [around]);
  const screen = wearer === undefined ? undefined : screens.get(MINE + wearer)?.doc;
  const all = useMemo(() => {
    const worn = screen ? wornOn({ screen }) : PLAIN;
    const drawn = oneCard(worn, { id: "one", widget: SAMPLE, at: [0, 0, 1, 1] }, WIDE, HIGH);
    return STARTS.map((start) => {
      const widget = begun(start, start.title, { known, can });
      return { start, screen: drawn, widgets: widget && { [SAMPLE]: widget } };
    });
  }, [known, can, screen]);
  const offered = all.filter(({ widgets }) => widgets);
  const others = all.filter(({ widgets }) => !widgets);
  const on = offered.find(({ start }) => start.id === chosen) ?? offered[0];

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const title = typed.trim() || USUAL;
    const widget = on && begun(on.start, title, { known, can });
    if (!widget || isBusy) return;
    begin();
    setWhy(undefined);
    const made = await makeNew(widget, around, onAway);
    if (!isOpen.current)
      return say("why" in made ? `Couldn't create ${title}. ${made.why}` : `Created ${title}. Find it in Widgets.`);
    end();
    if ("why" in made) return setWhy(`Couldn't create widget. ${made.why}`);
    say(`Created ${title}. Changes now save automatically.`);
    go("builder", ...made.name.split("/"));
  };
  return (
    <form className={styles.new} onSubmit={(event) => void submit(event)}>
      <div className={styles.name}>
        <Field label="Its name">
          <Text
            autoFocus
            value={typed}
            placeholder={USUAL}
            maxLength={LONGEST}
            onChange={({ target }) => setTyped(target.value)}
          />
        </Field>
      </div>
      <fieldset className={styles.starts}>
        <legend>Start with</legend>
        {offered.map(({ start: { id, title, about }, screen, widgets }) => (
          <label key={id} className={styles.start}>
            <input type="radio" name="start" checked={id === on?.start.id} onChange={() => choose(id)} />
            <Small name={MINE + (wearer ?? "none")} screen={screen} widgets={widgets} />
            <b>{title}</b>
            <small>{about}</small>
          </label>
        ))}
      </fieldset>
      {others.length > 0 && (
        <small className={styles.others}>
          {`Nothing here gives something for these now: ${others.map(({ start }) => start.title).join(", ")}.`}
        </small>
      )}
      {isAway && <Note kind="alert">{IS_AWAY.replace("copy", "widget")}</Note>}
      {why && <Note kind="alert">{why}</Note>}
      <Buttons>
        <Button onClick={() => go("widgets")} disabled={isHeld}>
          Cancel
        </Button>
        <Button kind="main" type="submit" disabled={isBusy}>
          {isBusy ? "Creating…" : "Create widget"}
        </Button>
      </Buttons>
    </form>
  );
}
