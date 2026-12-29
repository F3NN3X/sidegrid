import { useMemo, useState } from "react";
import type { Scene, SceneStep, Scenes } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { MenuButton } from "../../../ui/menu.tsx";
import { Empty, Note } from "../../../ui/note.tsx";
import { useAround } from "../../draw/around.ts";
import { type AsDisplay, useDrawn } from "../../draw/drawn.ts";
import { Old } from "../../draw/where.tsx";
import type { Doc } from "../../files/document.ts";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { FormProvider, useFormAround } from "../../form/around.tsx";
import { stepInWords } from "../../form/words.ts";
import { go } from "../../frame/address.ts";
import { useDisplays } from "../../frame/displays.ts";
import { Layout } from "../../frame/layout.tsx";
import { say } from "../../frame/messages.tsx";
import { Top } from "../../frame/top.tsx";
import { Waiting } from "../../frame/waiting.tsx";
import { RUN, SCENE } from "../../pick/action/steps.ts";
import { usesOf } from "../../pick/program/list.ts";
import styles from "../alerts/alerts.module.css";
import { BARE } from "../alerts/look.tsx";
import { Tabs } from "../tabs.tsx";
import { UndoButtons, useUndo } from "../undo.tsx";
import { addScene, idOf, MOST, NONE, needsDisplay, pagesOf, removeScene } from "./changes.ts";
import { SceneEditor } from "./editor.tsx";
import { run, type Stand, useStands } from "./now.ts";

const USUAL: AsDisplay = {};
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
    const [title, own] = ["New scene", idOf(doc, "New scene")];
    file.change(addScene(own, title));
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
          {doc.scenes.map(({ id, title, steps }) => {
            const { color, words } = standOf(id);
            const more = steps.length > 3 ? `, and ${steps.length - 3} more` : "";
            return (
              <li key={id}>
                <button type="button" onClick={() => go("rules", "scenes", id)}>
                  <b>{title}</b>
                  <span>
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
  const uses = around && usesOf(id, around, [], { command: RUN, key: SCENE, list: "scenes" });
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
          <Try {...{ scene, file }} isRunning={stand.isRunning} />
          <Button
            kind="bare"
            icon="trash"
            tip="Delete the scene"
            onClick={() => {
              file.change(removeScene(id));
              go("rules", "scenes");
              say(
                uses?.length
                  ? `Scene deleted. Its buttons do nothing now: ${uses.join("; ")}. Press Ctrl+Z to undo.`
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
          : "No button runs this scene yet. Add the Scenes widget to a page, or give a button the action Run a scene."}
      </p>
    </>
  );
}

/** Does it now, on the display that is chosen when it is about one. */
function Try({ scene, file, isRunning }: { scene: Scene; file: Doc<Scenes>; isRunning: boolean }) {
  const displays = useDisplays();
  const [why, setWhy] = useState<string>();
  /** The display it was asked for, when something in it has to be confirmed. */
  const [asked, setAsked] = useState<{ on: string | undefined }>();
  const all = Array.isArray(displays) ? displays.filter(({ connections }) => connections > 0) : [];
  const isShown = needsDisplay(scene);
  const begin = async (on: string | undefined, isSure = false) => {
    setWhy(undefined);
    setAsked(undefined);
    // The server runs the one that is saved.
    await file.flush();
    const { why, asks } = await run(scene.id, on, isSure);
    if (asks) setAsked({ on });
    else setWhy(why);
  };
  const isOff = scene.steps.length === 0 || isRunning || (isShown && all.length === 0);
  const tip = isShown && all.length === 0 ? "Connect a display first" : "Runs all steps now";
  return (
    <>
      {why && <Note kind="alert">{why}</Note>}
      {asked ? (
        <>
          <span role="status">An action in it needs confirmation.</span>
          <Button kind="main" onClick={() => begin(asked.on, true)}>
            Run it
          </Button>
          <Button onClick={() => setAsked(undefined)}>Cancel</Button>
        </>
      ) : isShown && all.length > 1 ? (
        <MenuButton
          label="Try it on a display"
          disabled={isOff}
          items={all.map(({ id, title }) => ({ id, title: `On ${title}`, onChoose: () => begin(id) }))}
        >
          Try it
        </MenuButton>
      ) : (
        <span data-tip={tip}>
          <Button disabled={isOff} onClick={() => begin(all[0]?.id)}>
            Try it
          </Button>
        </span>
      )}
    </>
  );
}
