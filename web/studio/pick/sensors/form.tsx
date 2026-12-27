import { type FormEvent, useEffect, useRef, useState } from "react";
import type { WireConnection, WireConnectionKind, WireSensorTry, WireTried } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import {
  addressIn,
  addressOf,
  INFOPANEL,
  NO_ADDRESS,
  RUST_PANEL,
  short,
  withAddress,
} from "../../files/sensor-address.ts";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { say } from "../../frame/messages.tsx";
import { isTyped, leave, useUnsaved } from "../../frame/unsaved.tsx";
import { send, whyNot } from "../../server.ts";
import { ConnectionForm } from "../connection/form.tsx";
import { choose, isFar, TITLES, type Which } from "./programs.ts";
import styles from "./sensors.module.css";

/** What is typed for Rust Panel, among what isn't saved. */
const FORM = "sensors";
const GONE = "The server doesn't answer.";
const NOT_SAVED = "Not saved: the server doesn't answer. Try it again.";
const no = (say: string) => ({ ok: false, say });

/** The form of one of the two that is open. */
export interface OpenForm {
  of: Which;
  /** It was chosen, and has to be connected first: the choice counts once that is saved. */
  chooses?: boolean;
}

interface Props {
  open: OpenForm;
  connections: readonly WireConnection[];
  kinds: readonly WireConnectionKind[];
  onDone: () => void;
  /** What is connected is another now. `say`: what is left to do there. */
  onChange: (say?: string) => void;
}

/** Where one of the two programs is, or how it is connected. */
export function SensorForm({ open, connections, kinds, onDone, onChange }: Props) {
  const { file, ...settings } = useFile("settings");
  /** What was chosen when it was opened. */
  const [before] = useState(addressIn(settings.doc));
  const saved = connections.find((one) => one.for === open.of);
  const kind = kinds.find((one) => one.for === open.of);
  if (open.of === "rust-panel") return <RustPanelForm onDone={onDone} />;
  if (!kind) return null;
  const done = (say?: string) => {
    onDone();
    onChange(say);
  };
  return (
    <ConnectionForm
      kind={kind}
      saved={saved}
      note={open.chooses ? "Once this is saved, the sensors come from InfoPanel 2." : undefined}
      onDone={done}
      // What was chosen in the meantime stays.
      onKept={() => open.chooses && addressIn(file.state().doc) === before && void choose(file, INFOPANEL)}
      onSaved={done}
      onChange={onChange}
      onGone={done}
      onSignIn={() => {}}
    />
  );
}

type Where = "here" | "far";
const WHERE = [
  { value: "here", title: "This PC" },
  { value: "far", title: "Another PC" },
] as const;

/** Rust Panel, on this PC or at an address. What is saved here is what the sensors come from. */
export function RustPanelForm({ onDone }: { onDone: () => void }) {
  const { file, ...settings } = useFile("settings");
  const now = addressIn(settings.doc);
  const form = useRef<HTMLFormElement>(null);
  const [before] = useState<Where>(isFar(now) ? "far" : "here");
  const [where, setWhere] = useState(before);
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
  useUnsaved(FORM, () => isSaving.current || where !== before || isTyped(form.current));
  /** Undefined: what is typed is no address of it. */
  const typed = () => {
    if (where === "here") return RUST_PANEL;
    const address = addressOf(String(new FormData(form.current ?? undefined).get("address") ?? ""));
    return address === INFOPANEL ? undefined : address;
  };

  const attempt = async () => {
    const address = typed();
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
    const address = typed();
    if (!address) return setSaid(no(NO_ADDRESS));
    setSaid(undefined);
    setDoing("saving");
    isSaving.current = true;
    const made = file.change((doc) => withAddress(doc, address));
    const isSaved = await made.save();
    isSaving.current = false;
    if (isSaved) {
      say(`The sensors come from ${isFar(address) ? short(address) : TITLES["rust-panel"]} now.`);
      if (isOpen.current) onDone();
      return;
    }
    const state = file.state();
    made.takeBack();
    setDoing(undefined);
    setSaid(no(state.is === "gone" ? NOT_SAVED : (troubleOf(state) ?? "It can't be saved now.")));
  };
  return (
    <form ref={form} onSubmit={onSubmit} aria-label="Rust Panel">
      <Details title="Rust Panel" about="The sensors of a PC" onClose={() => leave(onDone, { whose: FORM })}>
        <Group>
          <p className={styles.about}>
            Rust Panel has to run there, with the Data API on in its settings. Once this is saved, the sensors come from
            it.
          </p>
          <Field label="Where it runs">
            <Segments options={WHERE} value={where} onValue={setWhere} />
          </Field>
          {where === "far" && settings.doc && (
            <Field label="Address" hint="The other PC has to allow it, in Rust Panel's settings and in its firewall.">
              <Text
                name="address"
                defaultValue={isFar(now) ? now : ""}
                placeholder="192.168.1.20:39210"
                maxLength={300}
              />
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
