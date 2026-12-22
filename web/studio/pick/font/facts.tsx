import { Note } from "../../../ui/note.tsx";
import styles from "./font.module.css";
import type { OwnFont } from "./mine.ts";
import { lettersOf, Sample } from "./sample.tsx";

const NAMES: Record<string, string> = {
  100: "Thin",
  200: "Very light",
  300: "Light",
  400: "Normal",
  500: "Medium",
  600: "Half bold",
  700: "Bold",
  800: "Heavy",
  900: "Very heavy",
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
    { name: "capital letters", has: /[A-Z]/, of: 26 },
    { name: "small letters", has: /[a-z]/, of: 26 },
  ].map((one) => ({ ...one, left: all.filter((letter) => one.has.test(letter)) }));
  const whole = groups.filter(({ left, of }) => left.length === of);
  const single = all.filter((letter) => !whole.some(({ has }) => has.test(letter)));
  const words = [...whole.map(({ name }) => name), ...single.slice(0, 12)];
  const more = single.length > 12 ? ` and ${single.length - 12} more` : "";
  return `It has no ${words.join(", ")}${more}. Those are drawn in the usual font.`;
}

/** What is to say of a font of the library: how it looks, what it has, and whose it is. */
export function Facts({ font: { id, title, about } }: { font: OwnFont }) {
  const lacks = lacksInWords(about.lacks);
  const from = about.google ? "From Google, kept on this PC." : "Your own.";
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
      ? "A weight stays here when you export what uses it, if its own licence doesn't say that others may have it."
      : "So it stays here when you export what uses it, as nobody knows if others may have it.";
  return (
    <p>
      <small>
        {licence ? `Its licence: ${licence}. ` : "It says nothing of a licence. "}
        {by && `${by.replace(/\.$/, "")}. `}
        {free ? "It goes along when you export what uses it." : stays}
      </small>
    </p>
  );
}
