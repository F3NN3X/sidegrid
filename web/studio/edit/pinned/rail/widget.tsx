import { useCallback, useMemo, useState } from "react";
import type { Card, RailWidget, Setting } from "../../../../formats/types.ts";
import { Dialog } from "../../../../ui/dialog.tsx";
import { wornOn } from "../../../draw/one.ts";
import { WEB_PAGE } from "../../../editor.ts";
import { put } from "../../../files/fields.ts";
import { FormProvider } from "../../../form/around.tsx";
import { Form } from "../../../form/form.tsx";
import { type Chosen, GONE } from "../../../form/settings.ts";
import { widgetsOf } from "../../../pick/widget/kinds.ts";
import { Shelf } from "../../../pick/widget/shelf.tsx";
import { ofWidget } from "../../../pick/widget/thing.ts";
import { Connection } from "../../card/connection.tsx";
import type { SetCard } from "../../card/panel.tsx";
import type { Editing } from "../../editing.ts";
import { Gone } from "../../several/gone.tsx";
import { Does } from "./key.tsx";
import type { SetOne } from "./look.tsx";
import styles from "./rail.module.css";

const NONE: readonly Setting[] = [];

/** A small widget on the rail: what it asks, and what a touch does. */
export function WidgetFields(props: { edit: Editing; item: RailWidget; setOne: SetOne<RailWidget> }) {
  const { edit, item, setOne } = props;
  const { around, drawn, screen } = edit;
  const widget = around.widgets.get(item.widget)?.doc;
  // It is a card in all but where it lies.
  const card = item as unknown as Card;
  const setCard = setOne as unknown as (...given: Parameters<SetCard>) => void;
  const setSettings = useCallback<Parameters<typeof Form>[0]["onChange"]>(
    (change, how) => {
      setOne(
        (now) => {
          const next = change(now.settings as Chosen | undefined);
          return next === GONE ? undefined : put(now, "settings", next);
        },
        { ...how, as: how.as && `set ${how.as}` },
      );
      return undefined;
    },
    [setOne],
  );
  return (
    <FormProvider card={card} widget={widget} drawn={drawn} pages={screen.pages}>
      {!widget && <Gone edit={edit} widget={item.widget} />}
      <Connection {...{ edit, card, widget }} setCard={setCard as SetCard} />
      <Form
        id="rail.settings"
        settings={widget?.settings ?? NONE}
        chosen={item.settings as Chosen | undefined}
        // Only a card is shown in Sidegrid's own browser.
        hidden={item.widget === WEB_PAGE ? ["keep", "runs", "sees", "agent"] : undefined}
        onChange={setSettings}
      />
      <Does item={item} on="tap" label="On tap" none="Default widget action." setOne={setOne} />
      <Does item={item} on="hold" label="On hold" none="Nothing more." setOne={setOne} />
    </FormProvider>
  );
}

/** Any widget there is, for the rail. */
export function ChooseWidget(props: { edit: Editing; onChoose: (item: RailWidget) => void; onClose: () => void }) {
  const { edit, onChoose, onClose } = props;
  const { id, around, screen, page } = edit;
  const [asked, ask] = useState("");
  const widgets = useMemo(() => widgetsOf(around), [around]);
  const worn = useMemo(() => wornOn({ screen, page }), [screen, page]);
  return (
    <Dialog title="A widget for the rail" onClose={onClose}>
      <p className={styles.about}>
        It is as wide as the rail, so choose one that shows little, such as a single value.
      </p>
      <div className={styles.shelf}>
        <Shelf
          {...{ around, worn, widgets, asked }}
          name={`mine/${id}`}
          onAsk={ask}
          onChoose={(one) => {
            const { widget, connection } = ofWidget(around, one);
            onChoose({ id: widget.split("/").at(-1) ?? widget, widget, ...(connection && { connection }) });
          }}
        />
      </div>
    </Dialog>
  );
}
