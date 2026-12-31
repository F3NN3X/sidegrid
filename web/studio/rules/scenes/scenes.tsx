import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import type { Scene, SceneStep, Scenes } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Dot } from "../../../ui/dot.tsx";
import list from "../../../ui/list.module.css";
import { MenuButton } from "../../../ui/menu.tsx";
import { Empty, Note } from "../../../ui/note.tsx";
import { useAround } from "../../draw/around.ts";
import { type AsDisplay, useDrawn } from "../../draw/drawn.ts";
import { Old } from "../../draw/where.tsx";
import type { Doc, State } from "../../files/document.ts";
import { same } from "../../files/parts.ts";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { FormProvider, useFormAround } from "../../form/around.tsx";
import { sentence, stepInWords } from "../../form/words.ts";
import { go } from "../../frame/address.ts";
import { useDisplays } from "../../frame/displays.ts";
import { Layout } from "../../frame/layout.tsx";
import { say } from "../../frame/messages.tsx";
import { Top } from "../../frame/top.tsx";
import { Waiting } from "../../frame/waiting.tsx";
import { NOT, notByItself } from "../../pick/action/itself.ts";
import { RUN, SCENE } from "../../pick/action/steps.ts";
import { count, usesOf } from "../../pick/program/list.ts";
import styles from "../alerts/alerts.module.css";
import { BARE } from "../alerts/look.tsx";
import { Tabs } from "../tabs.tsx";
import { UndoButtons, useUndo } from "../undo.tsx";
import { addScene, idOf, MOST, NONE, needsDisplay, pagesOf, removeScene } from "./changes.ts";
import { aboutOf, SceneEditor } from "./editor.tsx";
import { back, CHANGED, run, type Stand, stop, useStands } from "./now.ts";

const USUAL: AsDisplay = {};
/** What runs one. */
const RUNS = { command: RUN, key: SCENE, list: "scenes" };
/** Scenes stand on no card. */
const NO_CARD = { id: "" };

/** Several actions with one name. The address names the scene that is open: `#rules/scenes/night`. */
export function ScenesTab({ rest: [id] }: { rest: string[] }) {
  const { file, ...state } = useFile("scenes", undefined, NONE);
  const drawn = useDrawn(BARE, USUAL);
  const screens = useAround()?.screens;
  const pages = useMemo(() => screens && pagesOf(screens), [screens]);
  const { doc, is, why } = state;
  useUndo(file, state);
  const trouble = troubleOf(state);
  return (
    <>
      <Top title="Rules" about="Scenes">
        <span className={styles.space} />
        {state.hasOld && <Old onTake={() => file.takeOld()} onDrop={() => file.dropOld()} what="list of scenes" />}
        <UndoButtons {...{ file, state }} />
      </Top>
      <Layout list={<Tabs on="scenes" />}>
        {is === "broken" ? (
          <Empty icon="alert" title="Can't open scenes. Check the server and try again.">
            {why && <p>{why}</p>}
          </Empty>
        ) : !doc || !drawn ? (
          <Waiting />
        ) : (
          <FormProvider card={NO_CARD} widget={undefined} {...{ drawn, pages }} isScene>
            <div className={styles.middle}>
              {trouble && <Note kind="alert">{trouble}</Note>}
              <Middle key={id ?? ""} {...{ id, doc, file }} />
            </div>
          </FormProvider>
        )}
      </Layout>
    </>
  );
}

interface Props {
  doc: Scenes;
  file: Doc<Scenes>;
}

function Middle({ id, doc, file }: Props & { id: string | undefined }) {
  const standOf = useStands();
  const around = useFormAround();
  if (id !== undefined) {
    const scene = doc.scenes.find((one) => one.id === id);
    if (scene) return <One {...{ scene, file }} stand={standOf(id)} />;
    return (
      <Empty icon="list" title="Scene no longer available">
        <Button onClick={() => go("rules", "scenes")}>All scenes</Button>
      </Empty>
    );
  }
  const isFull = doc.scenes.length >= MOST.scenes;
  const add = () => {
    const own = idOf();
    file.change(addScene(own, "New scene"));
    go("rules", "scenes", own);
  };
  const does = (step: SceneStep) => stepInWords(step.do, around);
  return (
    <>
      <header className={styles.head}>
        <div>
          <h2>Scenes</h2>
          <p>Several actions with one name, done one after another. Run a scene from a button on a display.</p>
        </div>
      </header>
      {doc.scenes.length > 0 && (
        <ul className={styles.list} aria-label="Scenes">
          {doc.scenes.map(({ id, title, steps, when }) => {
            const { color, words } = standOf(id);
            const more = steps.length > 3 ? `, and ${steps.length - 3} more` : "";
            return (
              <li key={id}>
                <button type="button" onClick={() => go("rules", "scenes", id)}>
                  <b>{title}</b>
                  <span>
                    {when !== undefined && "Runs by itself. "}
                    {steps.length === 0 ? "No steps yet" : `${steps.slice(0, 3).map(does).join(", ")}${more}`}
                  </span>
                  <small>
                    <Dot state={color} />
                    <span>{words}</span>
                  </small>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <div className={styles.adds}>
        <Button kind={doc.scenes.length === 0 ? "main" : "plain"} icon="plus" disabled={isFull} onClick={add}>
          New scene
        </Button>
        {isFull && <small>{`There can be ${MOST.scenes} scenes at most.`}</small>}
      </div>
    </>
  );
}

function One({ scene, file, stand }: { scene: Scene; file: Doc<Scenes>; stand: Stand }) {
  const { id, title } = scene;
  const around = useAround();
  const { doc: displays } = useFile("displays");
  const uses = around && [
    ...usesOf(id, around, [], RUNS),
    ...(displays?.displays ?? [])
      .filter(({ gestures }) => count(gestures, id, RUNS) > 0)
      .map((display) => `gestures on ${display.title}`),
  ];
  return (
    <>
      <header className={styles.head}>
        <div>
          <Button kind="bare" icon="left" onClick={() => go("rules", "scenes")}>
            All scenes
          </Button>
          <h2>{title}</h2>
          <p className={styles.word} role="status">
            <Dot state={stand.color} />
            <span>{stand.words}</span>
          </p>
        </div>
        <div className={styles.switches}>
          <Try {...{ scene, file, stand }} />
          <Button
            kind="bare"
            icon="trash"
            tip="Delete the scene"
            onClick={() => {
              file.change(removeScene(id));
              go("rules", "scenes");
              say(
                uses?.length
                  ? `Scene deleted. What ran it does nothing now: ${uses.join("; ")}. Press Ctrl+Z to undo.`
                  : "Scene deleted. Press Ctrl+Z to undo.",
              );
            }}
          />
        </div>
      </header>
      <SceneEditor {...{ scene, file }} />
      <p className={styles.dim}>
        {uses?.length
          ? `Used on: ${uses.join("; ")}.`
          : scene.when !== undefined
            ? "It runs by itself, and no button runs it yet."
            : "Nothing runs this scene yet. Add the Scenes widget to a page, or give a button the action Run a scene."}
      </p>
    </>
  );
}

/** Why the scenes can't be saved, and what to do. One step can be in the way of all of them, also in another scene. */
function unsaved(state: State<Scenes>): string {
  if (state.is === "refused")
    for (const { title, when, steps } of state.doc?.scenes ?? [])
      for (const [at, step] of steps.entries()) {
        const not = when !== undefined && notByItself(step.do);
        if (not) return `${title}, step ${at + 1}: ${NOT[not]}`;
      }
  return troubleOf(state) ?? "Try again.";
}

/** Does it now, on the display that is chosen when it is about one. First it says what that is: all of it happens for real. */
function Try({ scene, file, stand }: { scene: Scene; file: Doc<Scenes>; stand: Stand }) {
  const displays = useDisplays();
  const [why, setWhy] = useState<string>();
  /** Why it couldn't be saved, as the scene was then: once that is put right, it is no longer so. */
  const [lack, setLack] = useState<{ scene: Scene; why: string }>();
  // It can be saved later without a change to this scene: the server is back, or another scene was in the way.
  const isSaved = useSyncExternalStore(file.listen, file.state).is === "saved";
  useEffect(() => {
    if (isSaved) setLack(undefined);
  }, [isSaved]);
  const [asked, setAsked] = useState<{ on?: { id: string; title: string }; isAgain?: boolean }>();
  const all = Array.isArray(displays) ? displays.filter(({ connections }) => connections > 0) : [];
  const isShown = needsDisplay(scene);
  const ask = (on = all.at(0)) => {
    setWhy(undefined);
    setLack(undefined);
    setAsked({ on });
  };
  const begin = async () => {
    const on = asked?.on;
    setAsked(undefined);
    // The server runs the one that is saved. That has to be the one that was seen here.
    if (!(await file.flush())) {
      const why = `The scene isn't saved, so it wasn't run. ${unsaved(file.state())}`;
      return setLack({ scene, why });
    }
    const isSame = same(
      file.state().doc?.scenes.find(({ id }) => id === scene.id),
      scene,
    );
    const why = isSame ? await run(scene.id, on?.id, file.version()) : CHANGED;
    if (why !== CHANGED) return setWhy(why);
    // No file has this version, so it is read again.
    file.told("?");
    await file.flush();
    setAsked({ on, isAgain: true });
  };
  const isOff = scene.steps.length === 0 || (isShown && all.length === 0);
  const tip = isShown && all.length === 0 ? "Connect a display first" : "Runs all steps now";
  return (
    <>
      {why && <Note kind="alert">{why}</Note>}
      {!isSaved && lack?.scene === scene && <Note kind="alert">{lack.why}</Note>}
      {stand.canBack && (
        <span data-tip="Puts back what the scene changed. What was changed since stays as it is.">
          <Button onClick={async () => setWhy(await back(scene.id))}>Back</Button>
        </span>
      )}
      {stand.isRunning ? (
        <span data-tip="Leaves out the steps that are left">
          <Button onClick={async () => setWhy(await stop(scene.id))}>Stop</Button>
        </span>
      ) : isShown && all.length > 1 ? (
        <MenuButton
          label="Try it on a display"
          disabled={isOff}
          items={all.map((one) => ({ id: one.id, title: `On ${one.title}`, onChoose: () => ask(one) }))}
        >
          Try it
        </MenuButton>
      ) : (
        <span data-tip={tip}>
          <Button disabled={isOff} onClick={() => ask()}>
            Try it
          </Button>
        </span>
      )}
      {asked && (
        <Ask
          scene={scene}
          on={isShown ? asked.on?.title : undefined}
          isAgain={asked.isAgain}
          onRun={begin}
          onClose={() => setAsked(undefined)}
        />
      )}
    </>
  );
}

interface AskProps {
  scene: Scene;
  on?: string;
  /** Its steps are others than those that were said yes to. */
  isAgain?: boolean;
  onRun: () => void;
  onClose: () => void;
}

function Ask({ scene, on, isAgain, onRun, onClose }: AskProps) {
  const around = useFormAround();
  const foot = (
    <>
      <Button onClick={onClose}>Cancel</Button>
      <Button kind="main" onClick={onRun}>
        Run
      </Button>
    </>
  );
  return (
    <Dialog title={`Run ${scene.title} now?`} foot={foot} onClose={onClose}>
      {isAgain && <Note kind="alert">Your scenes changed, so it wasn't run. Check the steps again.</Note>}
      <p>{on === undefined ? "These steps are done for real:" : `These steps are done for real, on ${on}:`}</p>
      <ol className={list.told}>
        {scene.steps.map((step, at) => {
          const about = aboutOf(step);
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: two steps can be the same, and nothing is moved here.
            <li key={at}>{`${sentence(stepInWords(step.do, around))}${about ? `. ${about}` : ""}`}</li>
          );
        })}
      </ol>
    </Dialog>
  );
}
