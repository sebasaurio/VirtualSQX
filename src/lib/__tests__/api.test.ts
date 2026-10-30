import { describe, it, expect, vi, beforeEach } from "vitest";
import { api } from "../api";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

describe("api calls", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("should wrap string errors in an Error object", async () => {
    vi.mocked(invoke).mockRejectedValueOnce("Tauri backend string error");

    await expect(api.libraryStats()).rejects.toThrow("Tauri backend string error");

    vi.mocked(invoke).mockRejectedValueOnce("Tauri backend string error");
    try {
      await api.libraryStats();
    } catch(err) {
      expect(err).toBeInstanceOf(Error);
    }
  });

  it("should extract message from Error objects", async () => {
    vi.mocked(invoke).mockRejectedValueOnce(new Error("Tauri backend Error object"));

    await expect(api.libraryStats()).rejects.toThrow("Tauri backend Error object");
  });

  it("should stringify unknown error objects", async () => {
    vi.mocked(invoke).mockRejectedValueOnce({ custom: "error" });

    await expect(api.libraryStats()).rejects.toThrow("[object Object]");
  });
});
