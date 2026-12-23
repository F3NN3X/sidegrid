import type { WireDisplay } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Field } from "../../ui/field.tsx";
import styles from "./cards.module.css";
import { wordsOf } from "./display-card.tsx";

interface Props {
  display: WireDisplay;
  /** The screens it can be given. */
  screens: { value: string; title: string }[];
  onShow: (screen: string | undefined) => void;
  /** Opens the screen it shows. Left out: that isn't one of the user's. */
  onEdit?: () => void;
  onClose: () => void;
}

/** A display on another PC that edits: which screen it shows, and nothing else of it. */
export function DisplayElsewhere({ display, screens, onShow, onEdit, onClose }: Props) {
  return (
    <Details title={display.title} about={wordsOf(display, false)[1]} help="displays/what-it-shows" onClose={onClose}>
      <Group>
        {onEdit && (
          <Buttons>
            <Button icon="edit" onClick={onEdit}>
              Edit its screen
            </Button>
          </Buttons>
        )}
        <Field label="Screen">
          <Choice
            value={display.screen ?? ""}
            options={[{ value: "", title: "As displays without their own" }, ...screens]}
            onChange={(event) => onShow(event.target.value || undefined)}
          />
        </Field>
        <p className={styles.remotes}>The other settings of a display are on the PC that runs Sidegrid.</p>
      </Group>
    </Details>
  );
}
