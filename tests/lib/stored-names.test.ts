// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { moveOldKeys, renamedKey } from "@/lib/stored-names";

beforeEach(() => localStorage.clear());

const stored = () => Object.fromEntries(Object.keys(localStorage).map((k) => [k, localStorage.getItem(k)]));

describe("renamedKey", () => {
  it("names each old key by the new name", () => {
    expect(renamedKey("infopanel-dashboard:config:v1")).toBe("sidegrid:config:v1");
    expect(renamedKey("infopanel-dashboard:draft:v1:1-2-3-4")).toBe("sidegrid:draft:v1:1-2-3-4");
    expect(renamedKey("infopanel-dashboard:sent:v1:1-2-3-4")).toBe("sidegrid:sent:v1:1-2-3-4");
    expect(renamedKey("infopanel-dashboard:saved:v1")).toBe("sidegrid:saved:v1");
    expect(renamedKey("infopanel-studio:gauge-view")).toBe("sidegrid:gauge-view");
    expect(renamedKey("infopanel.studio.profile-shots")).toBe("sidegrid:profile-shots");
    expect(renamedKey("ips.qa.runs.v1")).toBe("sidegrid.qa.runs.v1");
  });

  it("leaves every other key alone, the new names and the data source's included", () => {
    for (const key of ["sidegrid:config:v1", "sidegrid.qa.zoom.v1", "studio:zoom", "infopanel", "infopanel-canvas", "ips"]) expect(renamedKey(key)).toBeNull();
  });
});

describe("moveOldKeys", () => {
  it("moves what an older version stored to the new name, and removes the old", () => {
    localStorage.setItem("infopanel-dashboard:config:v1", '{"version":20}');
    localStorage.setItem("infopanel-dashboard:draft:v1:a", "draft");
    localStorage.setItem("infopanel-dashboard:sent:v1:a", "sent");
    localStorage.setItem("ips.qa.zoom.v1", "zoom");
    localStorage.setItem("studio:zoom", "1");
    moveOldKeys();
    expect(stored()).toEqual({
      "sidegrid:config:v1": '{"version":20}',
      "sidegrid:draft:v1:a": "draft",
      "sidegrid:sent:v1:a": "sent",
      "sidegrid.qa.zoom.v1": "zoom",
      "studio:zoom": "1",
    });
  });

  it("keeps a value already under the new name: it is the newer one", () => {
    localStorage.setItem("infopanel-dashboard:config:v1", "old");
    localStorage.setItem("sidegrid:config:v1", "new");
    moveOldKeys();
    expect(stored()).toEqual({ "sidegrid:config:v1": "new" });
  });

  it("finds nothing to move the second time", () => {
    localStorage.setItem("infopanel-studio:gauge-view", "view");
    moveOldKeys();
    moveOldKeys();
    expect(stored()).toEqual({ "sidegrid:gauge-view": "view" });
  });

  it("frees the old value before writing the new, and puts it back when there is no room for it", () => {
    const writes: string[] = [];
    const quota = 1;
    const store = new Map<string, string>([["infopanel-dashboard:config:v1", "big"]]);
    const storage = {
      getItem: (k: string) => store.get(k) ?? null,
      removeItem: (k: string) => void store.delete(k),
      setItem: (k: string, v: string) => {
        writes.push(k);
        if (store.size >= quota || k.startsWith("sidegrid")) throw new DOMException("Full", "QuotaExceededError");
        store.set(k, v);
      },
    };
    Object.defineProperty(storage, "infopanel-dashboard:config:v1", { enumerable: true, value: "big" });
    moveOldKeys(storage as unknown as Storage);
    expect(writes).toEqual(["sidegrid:config:v1", "infopanel-dashboard:config:v1"]);
    expect([...store]).toEqual([["infopanel-dashboard:config:v1", "big"]]);
  });

  it("does nothing where storage is blocked", () => {
    const blocked = new Proxy({} as Storage, {
      ownKeys: () => {
        throw new DOMException("Denied", "SecurityError");
      },
    });
    expect(() => moveOldKeys(blocked)).not.toThrow();
    expect(() => moveOldKeys(undefined)).not.toThrow();
  });
});

describe("the modules that own a key", () => {
  it("read what an older version stored, on the first page after the update", async () => {
    localStorage.setItem("infopanel-dashboard:config:v1", JSON.stringify({ version: 1, activeProfile: "auto", profiles: [] }));
    localStorage.setItem("infopanel-dashboard:draft:v1:old", JSON.stringify({ base: null, config: { profiles: [] }, time: 1 }));
    vi.resetModules();
    const { hasStoredConfig } = await import("@/lib/layout");
    const { drafts } = await import("@/lib/config-drafts");
    expect(hasStoredConfig()).toBe(true);
    expect(drafts().map((d) => d.key)).toEqual(["sidegrid:draft:v1:old"]);
    expect(Object.keys(localStorage).some((k) => k.startsWith("infopanel"))).toBe(false);
  });
});
