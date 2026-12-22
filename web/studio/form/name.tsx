import { Field, Text } from "../../ui/field.tsx";
import { LONGEST } from "../files/whole.ts";

/** A name that is saved while it is typed. An empty one isn't: the one before it stays. */
export function Name({ title, onName }: { title: string; onName: (title: string) => void }) {
  return (
    <Field label="Name">
      <Text
        defaultValue={title}
        maxLength={LONGEST}
        onChange={(event) => {
          const next = event.target.value.trim();
          if (next) onName(next);
        }}
        onBlur={(event) => {
          if (!event.target.value.trim()) event.target.value = title;
        }}
      />
    </Field>
  );
}
