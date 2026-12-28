import { Note } from "../../../ui/note.tsx";
import styles from "./font.module.css";
import type { OwnFont } from "./mine.ts";
import { lettersOf, Sample } from "./sample.tsx";

const NAMES: Record<string, string> = {
  100: "Thin",
  200: "Extra light",
  300: "Light",
  400: "Normal",
  500: "Medium",
  600: "Semibold",
  700: "Bold",
  800: "Extra bold",
  900: "Black",
};

/** Such as `Light, Normal and Bold`. */
export function weightsInWords(weights: readonly (string | number)[]): string {
  const all = [...new Set(weights.map(String))].sort((a, b) => Number.parseInt(a, 10) - Number.parseInt(b, 10));
  const words = all.map((one) =>
    one.includes(" ") ? `every weight from ${one.replace(" ", " to ")}` : (NAMES[one] ?? one),
  );
  const last = words.pop() ?? "";
  const text = words.length > 0 ? `${words.join(", ")} and ${last}` : last;
  return text.charAt(0).toUpperCase() + text.slice(1).toLowerCase();
}

/** Which letters a font doesn't have, in a sentence. Undefined: it has all that are needed. */
export function lacksInWords(lacks: string): string | undefined {
  const all = [...lacks];
  if (all.length === 0) return undefined;
  const groups = [
    { name: "digits", has: /\d/, of: 10 },
    { name: "uppercase letters", has: /[A-Z]/, of: 26 },
    { name: "lowercase letters", has: /[a-z]/, of: 26 },
  ].map((one) => ({ ...one, left: all.filter((letter) => one.has.test(letter)) }));
  const whole = groups.filter(({ left, of }) => left.length === of);
  const single = all.filter((letter) => !whole.some(({ has }) => has.test(letter)));
  const words = [...whole.map(({ name }) => name), ...single.slice(0, 12)];
  const more = single.length > 12 ? ` and ${single.length - 12} more` : "";
  return `Missing ${words.join(", ")}${more}. The default font supplies them.`;
}

/** What is to say of a font of the library: how it looks, what it has, and whose it is. */
export function Facts({ font: { id, title, about } }: { font: OwnFont }) {
  const lacks = lacksInWords(about.lacks);
  const from = about.google ? "Downloaded from Google and saved locally." : "Your own.";
  return (
    <div className={styles.facts}>
      <p className={styles.sample}>
        <Sample of={lettersOf(id)}>0123456789 °C 47 % Aa Bb æøå</Sample>
      </p>
      <p>
        <b>{title}</b> {weightsInWords(about.faces.map(({ weight }) => weight))}. {from}
      </p>
      {lacks && (
        <Note>
          <p>{lacks}</p>
        </Note>
      )}
      <Licence about={about} />
    </div>
  );
}

function Licence({ about: { licence, by, free, faces } }: Pick<OwnFont, "about">) {
  const stays =
    faces.length > 1
      ? "A weight isn't included when you export what uses it, unless its licence says that others may have it."
      : "So it isn't included when you export what uses it, as it isn't known whether others may have it.";
  return (
    <p>
      <small>
        {licence ? `Its licence: ${licence}. ` : "No licence information. "}
        {by && `${by.replace(/\.$/, "")}. `}
        {free ? "Included when you export items that use it." : stays}
      </small>
    </p>
  );
}
