import styles from "./color.module.css";

/** What each colour of a theme is for, in words. */
export const ROLES = {
  accent: "Accent",
  card: "Card",
  text: "Text",
  title: "Title",
  label: "Small text",
  line: "Lines",
  lit: "What stands out",
  track: "Empty part of a bar",
  ok: "Good",
  warning: "Warning",
  danger: "Wrong",
  info: "Information",
  on: "On",
  off: "Off",
  dim: "Missing",
  ink: "Text on the accent",
  shadow: "Shadow",
  "series-1": "First line in a graph",
  "series-2": "Second line",
  "series-3": "Third line",
  "series-4": "Fourth line",
  "series-5": "Fifth line",
  "series-6": "Sixth line",
};
export const HEX = /^#[0-9a-f]{6}$/i;

interface Props {
  label: string;
  /** Undefined, or no colour: nobody knows it yet. */
  value: string | undefined;
  /** It tells each colour the pointer goes over. */
  onValue: (color: string) => void;
}

export function ColorInput({ label, value, onValue }: Props) {
  return (
    <input
      type="color"
      aria-label={label}
      className={styles.color}
      value={value && HEX.test(value) ? value.toLowerCase() : "#808080"}
      onChange={({ target }) => onValue(target.value)}
    />
  );
}
