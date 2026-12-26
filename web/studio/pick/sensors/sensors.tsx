import { type FormEvent, useEffect, useRef, useState } from "react";
import type {
  WireConnection,
  WireSensorProgram,
  WireSensorPrograms,
  WireSensorTry,
  WireSourceState,
  WireTried,
} from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Row, Rows } from "../../../ui/rows.tsx";
import {
  addressIn,
  addressOf,
  INFOPANEL,
  NO_ADDRESS,
  short,
  typedFor,
  withAddress,
} from "../../files/sensor-address.ts";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { go } from "../../frame/address.ts";
import { say } from "../../frame/messages.tsx";
import { isTyped, leave, useUnsaved } from "../../frame/unsaved.tsx";
import { theLive } from "../../live.ts";
import { ask, send, whyNot } from "../../server.ts";
import styles from "./sensors.module.css";

/** What is typed for them, among what isn't saved. */
export const FORM = "sensors";
const SOME = "A sensor program";
const GONE = "The server doesn't answer.";
const NOT_SAVED = "Not saved: the server doesn't answer. Try it again.";

/** Said only once it is so: what isn't saved stays as it was, and why is said beside it. */
async function save(file: ReturnType<typeof useFile<"settings">>["file"], address: string | undefined, words: string) {
  file.change((doc) => withAddress(doc, address));
  if (await file.flush()) say(words);
}

const no = (say: string) => ({ ok: false, say });

/** The programs that answer now, asked again whenever `when` is another one. */
function usePrograms(when: string): WireSensorProgram[] | undefined {
  const [programs, setPrograms] = useState<WireSensorProgram[]>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is asked again for each.
  useEffect(() => {
    let isOver = false;
    const read = async () => {
      const answer = await ask("/api/sensor-programs");
      if (!answer.ok || isOver) return;
      setPrograms(((await answer.json()) as WireSensorPrograms).programs);
    };
    // How the source is doing is known without it.
    read().catch(() => {});
    return () => {
      isOver = true;
    };
  }, [when]);
  return programs;
}

/** Whether there is a list of batteries. Undefined: nobody has said. */
function useBatteries(): boolean | undefined {
  const [has, setHas] = useState<boolean>();
  useEffect(() => theLive().listen("batteries", (_, value) => setHas(value !== null)), []);
  return has;
}

interface Props {
  state: WireSourceState | undefined;
  /** What is saved for InfoPanel 2. */
  infopanel?: WireConnection;
  /** How many readings there are. */
  count: number;
  isOpen: boolean;
  onOpen: () => void;
}

/** Which program the sensors of the PC come from, and what helps when there is none. */
export function Sensors({ state, infopanel, count, isOpen, onOpen }: Props) {
  const { file, ...settings } = useFile("settings");
  const chosen = addressIn(settings.doc);
  const programs = usePrograms(`${state?.state} ${state?.code} ${chosen}`) ?? [];
  const hasBatteries = useBatteries();
  const isRead = state?.state === "ok";
  /** Nothing was found on this PC: it is most likely not running yet. */
  const isNone = state?.state === "stopped" && state.code === "not-found" && !chosen;
  const main = programs.find((one) => one.main);
  const extra = programs.filter((one) => one.answers && !one.main);
  const trouble = troubleOf(settings);
  const button = (
    <Button aria-label="Change where the sensors come from" onClick={onOpen}>
      {isRead || chosen ? "Change" : "Give an address"}
    </Button>
  );
  const makeMain = ({ address, title = SOME }: WireSensorProgram) =>
    void save(file, address, `${title} is the main one now.`);
  /** Without the address, which the server says to nobody. */
  const why =
    state?.say && (chosen && chosen !== INFOPANEL ? `${state.say} The address is ${short(chosen)}.` : state.say);
  const openInfoPanel = () =>
    go("sources", "connections", ...(infopanel ? ["open", infopanel.id] : ["add", "infopanel"]));
  /** It has a row already when it is read, or answers beside the one that is. */
  const isListed = programs.some((one) => one.address === INFOPANEL && (one.answers || (one.main && isRead)));
  const isRustPanel = main?.title?.startsWith("Rust Panel") ?? false;
  return (
    <section aria-label="Sensors of this PC">
      <h2>Sensors of this PC</h2>
      <p className={styles.lead}>
        Processor, graphics card, memory, drives, fans, games and batteries. They come from Rust Panel or InfoPanel 2.
      </p>
      {trouble && <Note kind="alert">{trouble}</Note>}
      <Rows label="Sensor programs">
        {isRead ? (
          <Row
            state="ok"
            title={main?.title ?? SOME}
            about={
              <>
                {`The main one: widgets show what it says. ${count} readings`}
                {main && ` from ${short(main.address)}`}.{state.note && ` ${state.note}`}
              </>
            }
            on={isOpen}
            actions={
              <>
                {main?.address === INFOPANEL && (
                  <Button aria-label="Open the connection to InfoPanel 2" onClick={openInfoPanel}>
                    Connection
                  </Button>
                )}
                {button}
              </>
            }
          />
        ) : (
          <Row
            state={state?.state === "stopped" ? "bad" : "none"}
            title={state?.state === "stopped" ? "No sensors yet" : "Looking for the sensors…"}
            about={isNone ? "No sensor program answers on this PC." : why}
            on={isOpen}
            actions={button}
          >
            {isNone && (
              <ol className={styles.steps}>
                <li>Start Rust Panel on this PC.</li>
                <li>Turn on its Data API, in its settings.</li>
                <li>Wait a moment. Sidegrid finds it by itself, and the values are here.</li>
              </ol>
            )}
          </Row>
        )}
        {extra.map((one) => (
          <Row
            key={one.address}
            state="none"
            title={one.title ?? SOME}
            about={`Extra: it answers too, ${one.address === INFOPANEL ? "on" : "at"} ${short(one.address)}, and only the main one is read.`}
            actions={
              <Button
                aria-label={`Make ${one.title ?? SOME} the main one`}
                disabled={!settings.doc || settings.is === "broken"}
                onClick={() => makeMain(one)}
              >
                Make it the main one
              </Button>
            }
          />
        ))}
        {!isListed && (
          <Row
            state={infopanel?.state === "wrong" ? "bad" : infopanel?.state === "key" ? "warn" : "none"}
            title="InfoPanel 2"
            about={
              infopanel
                ? (infopanel.say ?? (infopanel.state === "off" ? "Off" : "Connected before, and not read now."))
                : "It can give the sensors too. It has to be connected first."
            }
            actions={
              <Button onClick={openInfoPanel}>{infopanel ? "Change InfoPanel 2" : "Connect InfoPanel 2"}</Button>
            }
          />
        )}
        {isRead && hasBatteries === false && (
          <Row
            state="none"
            title="Batteries"
            about={
              isRustPanel
                ? "How full your mouse, keyboard or headset is comes from Rust Panel's Battery plugin. Install it in Rust Panel."
                : "How full your mouse, keyboard or headset is comes only from Rust Panel, with its Battery plugin."
            }
          />
        )}
      </Rows>
    </section>
  );
}

/** Where the sensors come from: found on this PC, or at an address. */
export function SensorForm({ onDone }: { onDone: () => void }) {
  const { file, ...settings } = useFile("settings");
  const now = addressIn(settings.doc);
  const form = useRef<HTMLFormElement>(null);
  const [said, setSaid] = useState<Pick<WireTried, "ok" | "say">>();
  const [doing, setDoing] = useState<"trying" | "saving">();
  /** What is being saved can still be lost, though it is what the settings here say by then. */
  const isSaving = useRef(false);
  const isOpen = useRef(false);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);
  useUnsaved(FORM, () => isSaving.current || isTyped(form.current));
  const typed = () => String(new FormData(form.current ?? undefined).get("address") ?? "").trim();

  const attempt = async () => {
    const address = addressOf(typed());
    if (!address) return setSaid(no(NO_ADDRESS));
    setDoing("trying");
    setSaid(undefined);
    try {
      const answer = await send("POST", "/api/sensor-try", { address } satisfies WireSensorTry);
      setSaid(answer.ok ? ((await answer.json()) as WireTried) : no(await whyNot(answer)));
    } catch {
      setSaid(no(GONE));
    }
    setDoing(undefined);
  };
  /** The form is there until it is saved. What can't be isn't tried again behind it: the user sees it here, and can. */
  const onSubmit = async (event: FormEvent) => {
    event.preventDefault();
    const address = typed() ? addressOf(typed()) : undefined;
    if (typed() && !address) return setSaid(no(NO_ADDRESS));
    const words = address
      ? `The sensors come from ${address === INFOPANEL ? typedFor(address) : short(address)} now.`
      : "Sidegrid looks for the sensors on this PC.";
    setSaid(undefined);
    setDoing("saving");
    isSaving.current = true;
    const made = file.change((doc) => withAddress(doc, address));
    const isSaved = await made.save();
    isSaving.current = false;
    if (isSaved) {
      say(words);
      if (isOpen.current) onDone();
      return;
    }
    const state = file.state();
    made.takeBack();
    setDoing(undefined);
    setSaid(no(state.is === "gone" ? NOT_SAVED : (troubleOf(state) ?? "It can't be saved now.")));
  };
  return (
    <form ref={form} onSubmit={onSubmit} aria-label="Sensors of this PC">
      <Details
        title="Sensors of this PC"
        about="Which program is the main one"
        onClose={() => leave(onDone, { whose: FORM })}
      >
        <Group>
          <p className={styles.about}>
            Left empty, Sidegrid finds Rust Panel on this PC by itself, and else reads InfoPanel 2 when that is
            connected. Give an address when Rust Panel runs on another PC, or write InfoPanel 2 to have that one always.
          </p>
          {settings.doc && (
            <Field label="Address" hint="Another PC has to allow it in the program's settings and in its firewall.">
              <Text name="address" defaultValue={typedFor(now)} placeholder="Found by itself" maxLength={300} />
            </Field>
          )}
          {doing && <Note kind="status">{doing === "trying" ? "Trying…" : "Saving…"}</Note>}
          {said && <Note kind={said.ok ? "status" : "alert"}>{said.say}</Note>}
          <Buttons>
            <Button kind="main" type="submit" disabled={!settings.doc || doing !== undefined}>
              Save
            </Button>
            <Button disabled={doing !== undefined} onClick={attempt}>
              Try
            </Button>
          </Buttons>
        </Group>
      </Details>
    </form>
  );
}
