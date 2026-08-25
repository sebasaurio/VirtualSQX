import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { usePersistedState } from "../usePersistedState";

describe("usePersistedState", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("usa el valor inicial y persiste los cambios", () => {
    const { result } = renderHook(() => usePersistedState("k", "grid"));
    expect(result.current[0]).toBe("grid");

    act(() => result.current[1]("list"));
    expect(result.current[0]).toBe("list");
    expect(localStorage.getItem("k")).toBe('"list"');
  });

  it("recupera el valor guardado al montar", () => {
    localStorage.setItem("k", '"board"');
    const { result } = renderHook(() => usePersistedState("k", "grid"));
    expect(result.current[0]).toBe("board");
  });

  it("cae al inicial si el valor guardado no es válido", () => {
    localStorage.setItem("k", "no-json");
    const { result } = renderHook(() => usePersistedState("k", "grid"));
    expect(result.current[0]).toBe("grid");
  });
});