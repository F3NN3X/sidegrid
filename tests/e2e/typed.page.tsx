import { useState } from "react";
import { createRoot } from "react-dom/client";
import { NumberField } from "../../web/ui/number.tsx";

/** Two cards and one field for the card that is chosen, as an editor has it. */
function Editor({ keyed }: { keyed: boolean }) {
  const [sizes, setSizes] = useState<Record<string, number | undefined>>({ a: 1, b: 2 });
  const [card, setCard] = useState("a");
  return (
    <>
      <button type="button" onPointerDown={() => setCard("b")}>
        Card b
      </button>
      <NumberField
        key={keyed ? card : undefined}
        aria-label="Size"
        value={sizes[card]}
        max={50}
        onValue={(size) => setSizes((now) => ({ ...now, [card]: size }))}
      />
      <output>{JSON.stringify(sizes)}</output>
    </>
  );
}

createRoot(document.getElementById("app") as HTMLElement).render(<Editor keyed={location.hash === "#keyed"} />);
