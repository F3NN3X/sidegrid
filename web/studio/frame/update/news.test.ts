import { expect, test } from "vitest";
import { newsSince } from "./news.ts";

const LOG = "# What is new\n\n## 2.0.0-beta.10, today\n\n- C\n\n## 2.0.0-beta.9\n\n- B\n\n## 2.0.0-beta.1\n\n- A\n";

test("what is new is what came after the version that was there", () => {
  expect(newsSince(LOG, "2.0.0-beta.9")).toBe("## 2.0.0-beta.10, today\n\n- C\n\n");
  expect(newsSince(LOG, "2.0.0-beta.1")).toContain("- C\n\n## 2.0.0-beta.9\n\n- B");
  // Nobody knows that one: only of the newest.
  expect(newsSince(LOG, "1.9.9")).toBe("## 2.0.0-beta.10, today\n\n- C\n\n");
});
