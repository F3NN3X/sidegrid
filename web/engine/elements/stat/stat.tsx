import type { Stat } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import type { Scope } from "../../scope";
import { common } from "../common";
import { NumberElement } from "../number/number";
import { Line } from "../text/text";

export function StatElement({ spec, scope }: { spec: Stat; scope: Scope }) {
  const { stat, label, icon, over, size, state, min, max, levels, format, unit, zone } = spec;
  return (
    <div className="stat" {...common(spec)} data-over={over ? "" : undefined}>
      {icon && <Icon name={icon} scope={scope} />}
      <Line part="label" template={label ?? scope.label(stat)} zone={zone} scope={scope} />
      <NumberElement
        isInside
        spec={{ number: stat, size, state, min, max, levels, format, unit }}
        zone={zone}
        scope={scope}
      />
    </div>
  );
}
