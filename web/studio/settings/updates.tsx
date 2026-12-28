import { UpdateRow } from "../frame/update/row.tsx";
import { useUpdate } from "../frame/update/state.ts";
import type { Controlled } from "./controls.tsx";
import { oneOf } from "./controls.tsx";
import type { Row } from "./rows.ts";

export const Updates = ({ row }: { row: Row }) => <UpdateRow label={row.title} />;

const KINDS = [
  { value: "stable", title: "Stable" },
  { value: "beta", title: "Include betas" },
];

/** What isn't chosen goes by the version there is (desktop/src/updater.rs). So what is chosen is always written. */
export function Channel({ value, onValue }: Controlled) {
  const update = useUpdate();
  const chosen = value ?? (update?.beta ? "beta" : "stable");
  return oneOf("", KINDS)({ value: chosen, onValue });
}
