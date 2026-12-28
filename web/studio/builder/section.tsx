import { useState, useSyncExternalStore } from "react";
import type { Widget } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { type Around, useAround } from "../draw/around.ts";
import { Old } from "../draw/where.tsx";
import { isHeld, NO_CHANGE } from "../editor.ts";
import { idOf } from "../files/own.ts";
import { troubleOf } from "../files/trouble.ts";
import { files } from "../files/use.ts";
import { MINE } from "../files/whole.ts";
import { go } from "../frame/address.ts";
import { Layout } from "../frame/layout.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { Bench, type BenchProps } from "./bench.tsx";
import { cardFrom } from "./make.ts";
import { NewWidget } from "./new.tsx";
import { SaveQuestion } from "./save.tsx";
import { useOther, useOwn } from "./work.ts";

/**
 * Changes a widget. The address names it, and the screen and the card that the user came from: `#builder/sidegrid/cpu/desk/cpu`. Opening
 * one changes nothing.
 */
export default function Builder({ rest: [from = "", id = "", screen, card] }: SectionProps) {
  const around = useAround();
  // It stays so when the widget becomes the user's own.
  const [isFile, onFile] = useState(false);
  if (from === "new") return <NewWidget around={around} />;
  const name = `${from}/${id}`;
  if (!around) return <Nothing />;
  const doc = around.widgets.get(name)?.doc;
  if (isHeld(doc)) return <Nothing title="This widget can't be changed here">{NO_CHANGE}</Nothing>;
  const given = { around, name, from: { screen, card }, isFile, onFile };
  if (name.startsWith(MINE)) return <Own key={name} {...given} />;
  if (doc) return <Other key={name} {...given} widget={doc} />;
  return <Nothing title="Widget unavailable">Check whether its package is installed.</Nothing>;
}

/** Instead of the widget, with a title. Without one it is on its way. */
function Nothing({ title, children }: { title?: string; children?: string }) {
  return (
    <>
      <Top title="Edit widget" />
      <Layout>
        {title ? (
          <Empty icon="alert" title={title}>
            <p>{children}</p>
            <Button onClick={() => go("widgets")}>Go to Widgets</Button>
          </Empty>
        ) : (
          <Waiting />
        )}
      </Layout>
    </>
  );
}

type Given = Pick<BenchProps, "around" | "from" | "isFile" | "onFile"> & { name: string };

const NOBODY = () => () => {};
const NOTHING_OPEN = () => undefined;

/** One of the user's own: what is changed is saved at once. */
function Own({ name, ...given }: Given) {
  const { work, state, old } = useOwn(name);
  const { is, why, hasOld } = state;
  // Its script is a file of its own, and is saved with nobody looking at it too.
  const script = work?.widget.script ? files.open("scripts", idOf(name)) : undefined;
  const ofScript = useSyncExternalStore(script?.listen ?? NOBODY, script?.state ?? NOTHING_OPEN);
  if (!work) {
    if (is === "missing") return <Nothing title="Widget no longer available">It was deleted.</Nothing>;
    if (is === "broken")
      return (
        <Nothing title="This widget can't be opened">
          {why ?? "Can't read the widget file. Check the file or restore a backup."}
        </Nothing>
      );
    return <Nothing />;
  }
  const both = ofScript ? [state, ofScript] : [state];
  const trouble = both.map((one) => (one.is === "late" ? undefined : troubleOf(one))).find(Boolean);
  const saved: BenchProps["saved"] = trouble
    ? { color: "warn", words: "Not saved yet" }
    : is === "reading" || both.some((one) => one.is === "saving")
      ? { color: "none", words: "Saving" }
      : { color: "ok", words: "Saved" };
  return (
    <Bench
      {...{ work, saved, trouble, ...given }}
      tools={hasOld && <Old what="widget" onTake={old.take} onDrop={old.drop} />}
      onSave={() => {}}
    />
  );
}

/** One of Sidegrid or of a package: it stays as it is, and the first save makes one of the user's own from it. */
function Other({ name, widget, around, from, ...file }: Given & { widget: Widget; around: Around }) {
  const { work, draft, isKept } = useOther(name, widget);
  const [isAsked, ask] = useState(false);
  const saved: BenchProps["saved"] = work.canUndo
    ? { color: "warn", words: "Only here" }
    : { color: "none", words: "Nothing changed" };
  return (
    <>
      <Bench {...{ work, saved, around, from, ...file }} onSave={() => ask(true)} />
      {isAsked && (
        <SaveQuestion
          {...{ work, draft, around }}
          // Whatever theme it is looked at in meanwhile.
          card={cardFrom(around, name, from)}
          onClose={() => ask(false)}
          onMade={(made) => {
            isKept.current = true;
            const [, id = ""] = made.split("/");
            go("builder", "mine", id, ...(from.screen ? [from.screen] : []), ...(from.card ? [from.card] : []));
          }}
        />
      )}
    </>
  );
}
