import { useState } from "react";
import type { Action, Scene, SceneStep, Scenes } from "../../../formats/types.ts";
import { Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Switch } from "../../../ui/switch.tsx";
import type { Doc, How } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { LONGEST as LONGEST_TITLE } from "../../files/names.ts";
import { useFormAround } from "../../form/around.tsx";
import { Line } from "../../form/line.tsx";
import { Ordered } from "../../form/ordered.tsx";
import { changeItem, GONE } from "../../form/settings.ts";
import { stepInWords } from "../../form/words.ts";
import { AddStep, StepFields } from "../../pick/action/action.tsx";
import { ByItself, notByItself } from "../../pick/action/itself.ts";
import { kindOf } from "../../pick/action/steps.ts";
import { ConditionChooser } from "../../pick/condition/condition.tsx";
import { IconChoice } from "../../pick/icon/icon.tsx";
import styles from "../alerts/alerts.module.css";
import { addStep, LONGEST, MOST, muting, type OnScene, onScene, onSteps, onWhen, waiting } from "./changes.ts";
import { goesBack } from "./goes-back.ts";

/** Deeper than a card's own actions, so nothing here opens more buttons. */
const DEPTH = 1;

function TitleField({ scene, onChange }: { scene: Scene; onChange: (change: OnScene, how?: How) => void }) {
  const [typed, setTyped] = useState<string>();
  return (
    <Text
      value={typed ?? scene.title}
      maxLength={LONGEST_TITLE}
      onChange={({ target }) => {
        setTyped(target.value);
        const title = target.value.trim();
        if (title) onChange((now) => ({ ...now, title }), { as: "title", isTyped: true });
      }}
      onBlur={() => setTyped(undefined)}
    />
  );
}

/** How a step says what it does, when it waits first and when the scene goes on without it. */
export function aboutOf({ wait, else: other }: SceneStep) {
  const all = [wait && `Waits ${wait} s first`, other === "go-on" && "goes on if it fails"].filter(Boolean).join(", ");
  return all ? `${all.charAt(0).toUpperCase()}${all.slice(1)}` : undefined;
}

const NOT = {
  kind: "A scene that runs by itself can't do this. Remove the step, or run the scene only from a button.",
  mute: "This can be a microphone, and a scene that runs by itself only mutes one. Set it to On.",
  microphone:
    "A scene that runs by itself leaves microphones alone, but for muting them. Choose an output or a program.",
};

/** As long as it can have to hold, and what it is when nobody says, in seconds. */
const LASTS = { most: 3600, usual: 3 };

/** When it begins without anybody, and whether it goes back then. */
function ByItselfFields({ scene, onChange }: { scene: Scene; onChange: (change: OnScene, how?: How) => void }) {
  const { when, steps } = scene;
  const around = useFormAround();
  const others = steps.filter((step) => notByItself(step.do) === "kind");
  if (when === undefined && others.length > 0)
    return (
      <div className={styles.part}>
        <Line isTall label="Run by itself when">
          <p className={styles.dim}>
            {"Only a scene that changes nothing but sound, lights and the wallpaper can. "}
            {others.length > 2
              ? `${others.length} steps here do something else.`
              : `In the way: ${others.map((step) => stepInWords(step.do, around)).join(", ")}.`}
          </p>
        </Line>
      </div>
    );
  return (
    <div className={styles.part}>
      <Line isTall label="Run by itself when">
        <ConditionChooser
          value={when}
          none="It runs only when you press it."
          onChange={(change, how) =>
            onChange(
              (now) => {
                const next = change(now.when);
                return next === GONE ? undefined : onWhen(next)(now);
              },
              how && { ...how, as: how.as && `when ${how.as}` },
            )
          }
        />
      </Line>
      {when !== undefined && (
        <>
          <Line label="After so many seconds" hint="It has to be true, or over, for so long.">
            <NumberField
              value={scene.for ?? LASTS.usual}
              min={0}
              max={LASTS.most}
              onValue={(next) =>
                next !== undefined &&
                onChange((now) => put(now, "for", next === LASTS.usual ? undefined : next), { as: "for" })
              }
            />
          </Line>
          <Line label="Go back when it is over" hint="Not if you ran the scene yourself, or pressed Stop or Back.">
            <Switch
              checked={scene.back === true}
              onChange={() => onChange((now) => put(now, "back", now.back ? undefined : true))}
            />
          </Line>
          <p className={styles.dim}>After a change here the scene waits until this becomes true the next time.</p>
        </>
      )}
    </div>
  );
}

export function SceneEditor({ scene, file }: { scene: Scene; file: Doc<Scenes> }) {
  const { id, icon, steps } = scene;
  const around = useFormAround();
  const onChange = (change: OnScene, how?: How) =>
    file.change(onScene(id, change), how && { ...how, as: how.as && `${id} ${how.as}` });
  return (
    <ByItself value={scene.when !== undefined}>
      <div className={styles.editor}>
        <div className={styles.part}>
          <Line isTall label="Name">
            <TitleField {...{ scene, onChange }} />
          </Line>
          <Line isWide label="Icon">
            <IconChoice
              value={icon ?? ""}
              none="None"
              onValue={(next) => onChange((now) => put(now, "icon", (next || undefined) as Scene["icon"]))}
            />
          </Line>
        </div>
        <ByItselfFields {...{ scene, onChange }} />
        <div className={styles.part}>
          <Ordered
            label="Steps"
            items={steps}
            say={(step) => {
              const { do: action } = step as SceneStep;
              const title = stepInWords(action, around, kindOf(action, DEPTH) !== undefined);
              const how = [aboutOf(step as SceneStep), goesBack(action) ? "Can go back" : "Can't go back"];
              return { title, about: how.filter(Boolean).join(". ") };
            }}
            isChanged={(before, now) => {
              const [a, b] = [before, now].map((step) => kindOf((step as SceneStep).do, DEPTH));
              return a !== undefined && a === b;
            }}
            onChange={(change) => onChange(onSteps(change))}
            inside={(item, at) => {
              const step = item as SceneStep;
              const set = (next: SceneStep, how?: How) =>
                onChange(onSteps(changeItem(step, at, next)), { ...how, as: how?.as && `${at} ${how.as}` });
              const not = scene.when !== undefined && notByItself(step.do);
              return (
                <>
                  {not && <Note kind="alert">{NOT[not]}</Note>}
                  <StepFields
                    step={step.do}
                    depth={DEPTH}
                    onValue={(action: Action, how) => set({ ...step, do: action }, how)}
                  />
                  <Line label="Wait first" hint="Seconds before this step.">
                    <NumberField
                      value={step.wait ?? 0}
                      min={0}
                      max={LONGEST.step}
                      onValue={(wait) => set(waiting(scene, at, wait), { as: "wait" })}
                    />
                  </Line>
                  <Line isTall label="If it fails">
                    <Segments
                      options={[
                        { value: "stop", title: "Stop the scene" },
                        { value: "go-on", title: "Go on" },
                      ]}
                      value={step.else ?? "stop"}
                      onValue={(next) => set(put(step, "else", next === "stop" ? undefined : next))}
                    />
                  </Line>
                </>
              );
            }}
          >
            {(open) =>
              steps.length < MOST.steps && (
                <AddStep
                  title={steps.length === 0 ? "Choose action" : "Next action"}
                  depth={DEPTH}
                  onAdd={(action) => {
                    onChange((now) => addStep(now.when === undefined ? action : muting(action))(now));
                    open();
                  }}
                />
              )
            }
          </Ordered>
        </div>
      </div>
    </ByItself>
  );
}
