import { describe, expect, it } from "vitest";
import { protectionFor } from "./protection";
import type { Protection } from "@/ipc/types";

const p: Protection = { id: "x", assetId: "a", startUs: 10, endUs: 20, reason: "coding", origin: "user", createdAt: "" };

describe("protectionFor", () => {
  it("uses half-open overlap on the same asset", () => {
    expect(protectionFor({ assetId: "a", startUs: 0, endUs: 10 }, [p])).toBeUndefined();
    expect(protectionFor({ assetId: "a", startUs: 20, endUs: 30 }, [p])).toBeUndefined();
    expect(protectionFor({ assetId: "a", startUs: 19, endUs: 30 }, [p])).toBe(p);
    expect(protectionFor({ assetId: "b", startUs: 0, endUs: 99 }, [p])).toBeUndefined();
  });
});
