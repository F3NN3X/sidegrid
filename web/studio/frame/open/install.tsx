// Installing a package in a dialog, wherever it is from: getting it, the question, and what the user can do with it then.
import { useEffect, useState } from "react";
import type { WireOffer } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { go } from "../address.ts";
import { useOffer } from "./offer.ts";
import styles from "./package-question.module.css";
import { PackageQuestion } from "./package-question.tsx";
import { takeFocus, UseScreen } from "./use-screen.tsx";
import { UseWidget } from "./use-widget.tsx";
import { Why } from "./why.tsx";

interface Props {
  title: string;
  /** What is chosen, where the title doesn't say it. */
  about?: string;
  help: string;
  /** What it is about: for another one it begins anew. */
  of: unknown;
  /** Has the server look at it. */
  get: () => Promise<Response>;
  /** Called each time something was done or refused. */
  after?: () => void;
  /** It is here already, so nothing comes after it is in. */
  isUpdate?: boolean;
  /** The version that was tried. When another one comes, the question says so. */
  tried?: string;
  onClose: () => void;
}

export function InstallDialog({ title, about, help, of, get, after, isUpdate, tried, onClose }: Props) {
  const [done, setDone] = useState<WireOffer>();
  const { offer, said, busy, choose, install, cancel } = useOffer(after, isUpdate ? onClose : setDone);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each.
  useEffect(() => void choose(get, tried), [of]);
  const close = () => {
    cancel();
    onClose();
  };
  const screens = done?.inside.screens ?? [];
  const alone = done && widgetAlone(done);
  const isAsking = offer && offer.ask !== "no" && !done;
  return (
    <Dialog
      help={help}
      title={done ? `${done.title} is installed` : title}
      onClose={close}
      foot={
        isAsking ? undefined : (
          <>
            <Button ref={done ? takeFocus : undefined} onClick={close}>
              {done && screens.length > 0 ? "Not now" : "Close"}
            </Button>
            {done?.inside.plugin && (
              <Button
                kind={screens.length > 0 ? undefined : "main"}
                onClick={() => {
                  close();
                  go("sources", "connections");
                }}
              >
                Go to Connections
              </Button>
            )}
          </>
        )
      }
    >
      {!done && about && <p className={styles.about}>{about}</p>}
      {busy && <Note kind="status">{busy}</Note>}
      {said && <Why said={said} />}
      {isAsking && (
        <PackageQuestion
          key={offer.offer}
          isBare
          offer={offer}
          tried={tried}
          busy={busy !== ""}
          onYes={(remove) => install(offer, true, remove)}
          onNo={close}
        />
      )}
      {done && alone && <UseWidget offer={done} {...alone} onDone={onClose} />}
      {done && !alone && screens.length === 0 && !done.inside.plugin && <p>{whereItIs(done)}</p>}
      {done?.inside.plugin && <p>It gives values once it is added under Data sources › Connections.</p>}
      {done &&
        screens.map(({ id }, at) => (
          <UseScreen key={id} name={`${done.id}/${id}`} isNext={at === 0} onDone={onClose} />
        ))}
    </Dialog>
  );
}

function whereItIs({ inside: { widgets, themes } }: WireOffer): string {
  if (widgets.length > 0) return "Its widgets are among the others now, in Edit and under Widgets.";
  if (themes.length > 0) return "It is under Theme now, among those from packages.";
  return "You find it in the Marketplace, with all that is installed.";
}

/** The widget that is all there is in a file somebody gave. */
function widgetAlone({ id, inside: { widgets, themes, screens, plugin } }: WireOffer) {
  const [own, ...more] = widgets;
  const isAlone = own && ![more, themes, screens].some(({ length }) => length > 0) && !plugin;
  return isAlone && id.startsWith("shared.") ? { name: `${id}/${own.id}`, title: own.title } : undefined;
}
