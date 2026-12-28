import { Tick } from "../../../ui/switch.tsx";
import styles from "./programs.module.css";

interface Props {
  label: string;
  items: readonly { id: string; title: string; about?: string }[];
  chosen: readonly string[];
  /** The last one stays: none at all would mean all of them. */
  keepsOne?: boolean;
  onChange: (chosen: string[]) => void;
}

/** Several of many. What is chosen and isn't among them any more is there too, so it can be taken away. */
export function Ticks({ label, items, chosen, keepsOne, onChange }: Props) {
  const gone = chosen.filter((id) => !items.some((one) => one.id === id));
  const all = [...gone.map((id) => ({ id, title: id, about: "isn't available now" })), ...items];
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset has its name in itself.
    <div role="group" aria-label={label} className={styles.ticks}>
      {all.map(({ id, title, about }) => {
        const isOn = chosen.includes(id);
        return (
          <Tick
            key={id}
            checked={isOn}
            disabled={keepsOne && isOn && chosen.length === 1}
            onChange={() => onChange(isOn ? chosen.filter((one) => one !== id) : [...chosen, id])}
          >
            {title}
            {about && <small> {about}</small>}
          </Tick>
        );
      })}
    </div>
  );
}
