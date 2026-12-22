import { useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import type { Condition, Widget } from "../../web/formats/types.ts";
import { useAround } from "../../web/studio/draw/around.ts";
import { FormProvider } from "../../web/studio/form/around.tsx";
import { Line } from "../../web/studio/form/line.tsx";
import { GONE } from "../../web/studio/form/settings.ts";
import { ConditionChooser } from "../../web/studio/pick/condition/condition.tsx";
import "../../web/ui/base.css";

const ANY = Array.from({ length: 8 }, (_, i) =>
  Array(i + 1)
    .fill("*")
    .join("."),
);

/** The chooser of a condition with nothing around it, as long as no section of the studio has one. The address says with which it begins. */
function Desk() {
  const around = useAround();
  const [value, setValue] = useState<Condition | undefined>(() => {
    const given = decodeURIComponent(location.hash.slice(1));
    return given ? JSON.parse(given) : undefined;
  });
  const drawn = useMemo(() => {
    if (!around) return undefined;
    const { known, units, connections, commands } = around;
    return { known, units, own: { values: ANY, connections, commands } } as never;
  }, [around]);
  if (!drawn) return null;
  return (
    <main style={{ width: "min(100%, 372px)", height: "100%", padding: 20, overflow: "auto" }}>
      <FormProvider card={{ id: "", widget: "" }} widget={{} as Widget} drawn={drawn}>
        <Line isTall label="Only when">
          <ConditionChooser
            value={value}
            none="Always."
            onChange={(change) =>
              setValue((now) => {
                const next = change(now);
                return next === GONE ? now : next;
              })
            }
          />
        </Line>
      </FormProvider>
      <output hidden>{JSON.stringify(value)}</output>
    </main>
  );
}

createRoot(document.getElementById("app") as HTMLElement).render(<Desk />);
