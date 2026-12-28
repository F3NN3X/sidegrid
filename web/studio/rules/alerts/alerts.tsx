import { useLayoutEffect, useRef, useState } from "react";
import type { Alert, Alerts } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { Empty, Note } from "../../../ui/note.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { type AsDisplay, useDrawn } from "../../draw/drawn.ts";
import { Old } from "../../draw/where.tsx";
import type { Doc } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { FormProvider } from "../../form/around.tsx";
import { go, replace } from "../../frame/address.ts";
import { useDisplays } from "../../frame/displays.ts";
import { Layout } from "../../frame/layout.tsx";
import { say } from "../../frame/messages.tsx";
import { Top } from "../../frame/top.tsx";
import { Waiting } from "../../frame/waiting.tsx";
import { useNameOf } from "../../pick/value/now.ts";
import { useWritten } from "../../pick/value/written.ts";
import { NotOfScreen } from "../island/asked.tsx";
import { Tabs } from "../tabs.tsx";
import { UndoButtons, useUndo } from "../undo.tsx";
import styles from "./alerts.module.css";
import { ForAll } from "./all.tsx";
import { addAlert, MOST_ALERTS, NONE, onAlert, removeAlert } from "./changes.ts";
import { AlertEditor } from "./editor.tsx";
import { BARE } from "./look.tsx";
import { NewAlert } from "./new.tsx";
import { Access } from "./notice.tsx";
import { showIt, useAlertsNow } from "./now.ts";
import { AllSwitch, List, Open } from "./overview.tsx";
import { type Word, wordOf } from "./word.ts";

const USUAL: AsDisplay = {};
/** Alerts stand on no card. */
const [NO_CARD, NO_WIDGET] = [{ id: "" }, undefined];

/** What warns you, and when. The address names the alert that is open: `#rules/alerts/hot`, or the value
 * that a new one is to be about: `#rules/alerts/new/gpu.temp`. */
export function AlertsTab({ rest: [id, about] }: { rest: string[] }) {
  const { file, ...state } = useFile("alerts", undefined, NONE);
  const drawn = useDrawn(BARE, USUAL);
  const said = useAlertsNow(state.is);
  const now = said === "gone" ? undefined : said;
  const { doc, is, why } = state;
  useUndo(file, state);
  const box = useRef<HTMLDivElement>(null);
  const last = useRef<string>(undefined);
  // One begins at its top, however far down the list it was. Back in the list it is where it can be seen.
  useLayoutEffect(() => {
    if (id !== undefined) box.current?.closest("main")?.scrollTo(0, 0);
    else if (last.current !== undefined)
      box.current?.querySelector(`[data-alert="${CSS.escape(last.current)}"]`)?.scrollIntoView({ block: "center" });
    last.current = id;
  }, [id]);
  const trouble = troubleOf(state);
  return (
    <>
      <Top title="Rules" about="Alerts">
        <span className={styles.space} />
        {state.hasOld && <Old onTake={() => file.takeOld()} onDrop={() => file.dropOld()} what="list of alerts" />}
        <UndoButtons {...{ file, state }} />
      </Top>
      <Layout list={<Tabs on="alerts" count={now?.open.length || undefined} />}>
        {is === "broken" ? (
          <Empty icon="alert" title="The alerts can't be opened">
            {why && <p>{why}</p>}
          </Empty>
        ) : !doc || !drawn ? (
          <Waiting />
        ) : (
          <FormProvider card={NO_CARD} widget={NO_WIDGET} drawn={drawn}>
            <div ref={box} className={styles.middle}>
              {trouble && <Note kind="alert">{trouble}</Note>}
              <NotOfScreen>
                <Middle key={`${id ?? ""} ${about ?? ""}`} {...{ id, about, doc, file, now }} />
              </NotOfScreen>
            </div>
          </FormProvider>
        )}
      </Layout>
    </>
  );
}

interface Props {
  id: string | undefined;
  about: string | undefined;
  doc: Alerts;
  file: Doc<Alerts>;
  now: Exclude<ReturnType<typeof useAlertsNow>, "gone">;
}

function Middle({ id, about, doc, file, now }: Props) {
  const [isNew, setNew] = useState(false);
  /** The form was just closed. */
  const isBack = useRef(false);
  const [failed, setFailed] = useState<string>();
  const nameOf = useNameOf();
  const written = useWritten();
  const timeOf = (at: number) => written(at, { type: "time", format: "short" });
  const momentOf = (at: number) => written(at, { type: "time", format: "seconds" });
  const word = (alert: Alert) => {
    const stand = now?.alerts.find((one) => one.id === alert.id);
    return wordOf(alert, { stand, isAllOff: doc.off === true, nameOf, timeOf, momentOf });
  };
  const isFull = doc.alerts.length >= MOST_ALERTS;
  // Another part of the studio asked for it. An alert can be called "new": that one has no value after it.
  const asked = id === "new" && about !== undefined;
  const full =
    asked && isFull
      ? `There can be ${MOST_ALERTS} alerts at most, so there is no room for one about “${nameOf(about)}”. Delete one first.`
      : undefined;
  const why = failed ?? full;
  const note = why && <Note kind="alert">{why}</Note>;
  if (asked && !isFull)
    return (
      <NewAlert
        about={about}
        usual={doc.look}
        onClose={() => (navigation.canGoBack ? history.back() : replace("rules", "alerts"))}
        onAdd={(alert) => {
          file.change(addAlert(alert));
          // The back button leads on to where one was, and not to the form again.
          replace("rules", "alerts");
          say(`${alert.title} is added.`);
        }}
      />
    );
  if (id !== undefined && !asked) {
    const alert = doc.alerts.find((one) => one.id === id);
    if (alert) return <One {...{ alert, doc, file, note }} word={word(alert)} onFail={setFailed} />;
    return (
      <Empty icon="alert" title="This alert isn't there any more">
        <Button onClick={() => go("rules", "alerts")}>All alerts</Button>
      </Empty>
    );
  }
  const close = () => {
    isBack.current = true;
    setNew(false);
  };
  if (isNew)
    return (
      <NewAlert
        usual={doc.look}
        onClose={close}
        onAdd={(alert) => {
          file.change(addAlert(alert));
          close();
          say(`${alert.title} is added.`);
        }}
      />
    );
  const add = (
    <Button
      kind={doc.alerts.length === 0 ? "main" : "plain"}
      icon="plus"
      disabled={isFull}
      onClick={() => setNew(true)}
      // The form took its place, and the keys come back to it.
      ref={(node) => {
        if (isBack.current) node?.focus();
        if (node) isBack.current = false;
      }}
    >
      New alert
    </Button>
  );
  return (
    <>
      <header className={styles.head}>
        <div>
          <h2>Alerts</h2>
          <p>An alert tells you on your displays when something is so, such as a graphics card that gets too hot.</p>
        </div>
        {doc.alerts.length > 0 && <AllSwitch {...{ doc, file, now, timeOf }} onFail={setFailed} />}
      </header>
      {note}
      {doc.alerts.some(({ notice, off }) => notice && !off) && <Access />}
      <Open {...{ now, timeOf }} onFail={setFailed} />
      {doc.alerts.length > 0 && <List {...{ doc, file }} wordOf={word} />}
      <div className={styles.adds}>
        {add}
        {isFull && <small>{`There can be ${MOST_ALERTS} alerts at most.`}</small>}
      </div>
      <ForAll {...{ doc, file }} />
    </>
  );
}

interface OneProps {
  alert: Alert;
  doc: Alerts;
  file: Doc<Alerts>;
  word: Word | undefined;
  note: React.ReactNode;
  onFail: (why: string | undefined) => void;
}

/** One that is there: how it stands, and all of it. */
function One({ alert, doc, file, word, note, onFail }: OneProps) {
  const { id, title, off, screens } = alert;
  const displays = useDisplays();
  const isOn =
    Array.isArray(displays) &&
    displays.some(
      ({ screen, connections }) =>
        connections > 0 && screen !== undefined && (!screens || (screens as string[]).includes(screen)),
    );
  return (
    <>
      <header className={styles.head}>
        <div>
          <Button kind="bare" icon="left" onClick={() => go("rules", "alerts")}>
            All alerts
          </Button>
          <h2>{title}</h2>
          <p className={styles.word} role="status">
            <Dot state={word?.color ?? "none"} />
            <span>{word?.words ?? "Asking the server"}</span>
          </p>
        </div>
        <div className={styles.switches}>
          <span
            data-tip={
              isOn ? "On each display it is for, as a try-out" : "No display that is on shows one of its screens"
            }
          >
            <Button
              disabled={!isOn}
              onClick={async () => {
                // The server shows the one that is saved.
                await file.flush();
                onFail(await showIt(id));
              }}
            >
              Show it now
            </Button>
          </span>
          <Switch
            aria-label={`Use ${title}`}
            checked={!off}
            onChange={({ target }) =>
              file.change(onAlert(id, (one) => put(one, "off", target.checked ? undefined : true)))
            }
          />
          <Button
            kind="bare"
            icon="trash"
            tip="Delete the alert"
            onClick={() => {
              file.change(removeAlert(id));
              go("rules", "alerts");
              say("The alert is deleted. Ctrl+Z takes it back.");
            }}
          />
        </div>
      </header>
      {note}
      <AlertEditor
        {...{ alert }}
        usual={doc.look}
        onChange={(change, how) => file.change(onAlert(id, change), { ...how, as: how?.as && `${id} ${how.as}` })}
      />
    </>
  );
}
