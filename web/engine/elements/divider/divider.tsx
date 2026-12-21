import type { Divider } from "../../../formats/types";
import { common } from "../common";

export const DividerElement = ({ spec }: { spec: Divider }) => <div data-part="divider" {...common(spec)} />;
