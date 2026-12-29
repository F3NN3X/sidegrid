import { expect, it } from "vitest";
import cases from "../../../../tests/cases/goes-back.json";
import type { Scene, Scenes } from "../../../formats/types.ts";
import { addScene, addStep, idOf, NONE, onScene, pagesOf, waiting } from "./changes.ts";
import { goesBack } from "./goes-back.ts";

it("a scene is made with an id of its own, and its steps are added", () => {
  const add = (doc: Scenes, title: string) => addScene(idOf(), title)(doc) as Scenes;
  const two = add(add(NONE, "Good night"), "Good night");
  const [first, second] = two.scenes.map(({ id }) => id);
  // Nobody else's button has it by luck, and one that is made after another was deleted isn't taken for that.
  for (const id of [first, second]) expect(id).toMatch(/^scene-[0-9a-f]{12}$/);
  expect(first).not.toBe(second);
  const next = onScene(second, addStep({ page: "main" }))(two) as Scenes;
  expect(next.scenes.map(({ steps }) => steps)).toEqual([[], [{ do: { page: "main" } }]]);
});

it("each step says whether it can go back, as the server does it", () => {
  expect(cases.commands.filter((name) => !goesBack({ do: name }))).toEqual([]);
  for (const name of ["pkg.acme.house.light", "obs.scene", "obs.record", "programs.start", "audio.solo", "screen.lock"])
    expect(goesBack({ do: name })).toBe(false);
  expect(goesBack({ page: "main" }) && goesBack({ screen: "mine/desk" })).toBe(true);
});

it("a step never waits longer than the file can have", () => {
  const step = (wait: number) => ({ do: { page: "main" }, wait });
  const scene = { id: "a", title: "A", steps: [...Array(5).fill(step(58)), step(3)] } as Scene;
  expect(waiting(scene, 5, 30).wait).toBe(10);
  expect(waiting({ ...scene, steps: [step(3)] } as Scene, 0, 90).wait).toBe(60);
  expect(waiting(scene, 5, 0)).not.toHaveProperty("wait");
});

it("a page of several screens is there once, and says where it is", () => {
  const doc = (title: string, ...ids: string[]) => ({ title, pages: ids.map((id) => ({ id, title: id })) });
  const all = [
    { name: "mine/desk", doc: doc("Desk", "main", "music") },
    { name: "mine/wall", doc: doc("Wall", "main") },
    { name: "sidegrid/starter", doc: doc("Starter", "pc") },
  ];
  const screens = new Map(all.map((one) => [one.name, one])) as unknown as Parameters<typeof pagesOf>[0];
  expect(pagesOf(screens)).toEqual([
    { id: "main", title: "main (Desk, Wall)" },
    { id: "music", title: "music (Desk)" },
  ]);
});
