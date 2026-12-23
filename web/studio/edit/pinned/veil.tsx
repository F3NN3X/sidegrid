import type { Box, Size } from "../../../engine/grid/place.ts";
import styles from "./pinned.module.css";

const around = ({ left, top, width, height }: Box) => `M${left} ${top}v${height}h${width}v${-height}z`;

/** The page lies pale behind what is pinned: this is over all of it but that. */
export const Veil = ({ size, boxes }: { size: Size; boxes: ReadonlyMap<string, Box> }) => (
  <svg
    aria-hidden="true"
    className={styles.veil}
    viewBox={`0 0 ${size.width} ${size.height}`}
    preserveAspectRatio="none"
  >
    {/* Together they are the holes, also where one lies on another. */}
    <mask id="pinned-holes" maskUnits="userSpaceOnUse" x="0" y="0" width={size.width} height={size.height}>
      <rect width={size.width} height={size.height} fill="#ffffff" />
      <path d={[...boxes.values()].map(around).join("")} fill="#000000" />
    </mask>
    <rect width={size.width} height={size.height} mask="url(#pinned-holes)" />
  </svg>
);
