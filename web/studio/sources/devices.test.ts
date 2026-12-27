import { expect, it } from "vitest";
import { devicesOf } from "./devices.ts";

it("takes the words before the reading for the device", () => {
  const labels = [
    ...["Core i9-14900K CPU Total", "Core i9-14900K Core #1 (Factor)", "Core i9-14900K Cores (Average)"],
    ...["GeForce RTX 5090 GPU Fan 2", "GeForce RTX 5090 GPU Core", "GeForce RTX 5090 Noise"],
    ...["Virtual Memory Memory", "Virtual Memory Memory Used"],
    ...["CPU Total", "CPU Core Max", "FPS", "Ethernet Upload Speed"],
  ];
  const devices = devicesOf(labels);
  expect(labels.map((label) => devices.get(label))).toEqual([
    ...["Core i9-14900K", "Core i9-14900K", "Core i9-14900K"],
    ...["GeForce RTX 5090", "GeForce RTX 5090", "GeForce RTX 5090"],
    ...["Virtual Memory", "Virtual Memory"],
    // No device, or only one that is of it.
    ...[undefined, undefined, undefined, undefined],
  ]);
});
