import { expect, it } from "vitest";
import { Turn } from "./turn";

const ring = { x: 100, y: 100, radius: 50 };
const at = (degrees: number, far = 45) => ({
  x: 100 + far * Math.cos((degrees * Math.PI) / 180),
  y: 100 + far * Math.sin((degrees * Math.PI) / 180),
});

it("counts how far a finger goes round, also over the place where the degrees begin again", () => {
  const turn = new Turn(ring, at(170));
  expect(turn.by(at(200))).toBeCloseTo(30);
  expect(turn.by(at(200, 90))).toBeCloseTo(0);
  expect(turn.by(at(190))).toBeCloseTo(-10);
});

it("one that goes through the middle turns nothing by that", () => {
  const turn = new Turn(ring, at(180));
  expect(turn.isOn).toBe(true);
  expect(turn.by(at(180, 5))).toBe(0);
  expect(turn.by(at(0))).toBe(0);
  expect(turn.by(at(10))).toBeCloseTo(10);
  // The same without a place in between.
  expect(new Turn(ring, at(180)).by(at(5))).toBe(0);
  expect(new Turn(ring, at(0, 5)).isOn).toBe(false);
});

it("one that comes down beside the ring is no turn", () => {
  expect(new Turn(ring, at(90, 55)).isOn).toBe(true);
  expect(new Turn(ring, at(90, 80)).isOn).toBe(false);
});
