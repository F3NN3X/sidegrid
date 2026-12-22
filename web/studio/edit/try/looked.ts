import { useMemo, useState } from "react";
import type { Shape } from "../shapes/sizes.tsx";
import type { Trying } from "./trying.ts";

/** How the screen is looked at now, in this window alone. Another screen begins as it is. */
export interface Looked {
  /** The values it is drawn with. */
  trying: Trying;
  onTrying: (trying: Trying) => void;
  /** Another size it lies in. Undefined: its own. */
  shape: Shape | undefined;
  onShape: (shape: Shape | undefined) => void;
  /** It is alone in the window, and the canvas under that draws nothing. */
  isPreview: boolean;
  onPreview: (isOpen: boolean) => void;
}

export function useLooked(): Looked {
  const [trying, onTrying] = useState<Trying>("now");
  const [shape, onShape] = useState<Shape>();
  const [isPreview, onPreview] = useState(false);
  return useMemo(() => ({ trying, onTrying, shape, onShape, isPreview, onPreview }), [trying, shape, isPreview]);
}
