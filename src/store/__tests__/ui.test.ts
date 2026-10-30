import { describe, it, expect, beforeEach } from "vitest";
import { useUiStore } from "../ui";

describe("useUiStore", () => {
  const initialState = useUiStore.getState();

  beforeEach(() => {
    useUiStore.setState(initialState, true);
  });

  it("should have correct initial state", () => {
    const state = useUiStore.getState();
    expect(state.search).toBe("");
    expect(state.folderId).toBeNull();
    expect(state.collectionId).toBeNull();
    expect(state.tagId).toBeNull();
    expect(state.status).toBeNull();
    expect(state.instrument).toBeNull();
    expect(state.broker).toBeNull();
    expect(state.duplicates).toBe(false);
    expect(state.recent).toBe(false);
    expect(state.orphans).toBe(false);
    expect(state.projectsView).toBe(false);
    expect(state.selectedProjectId).toBeNull();
  });

  it("should update search", () => {
    useUiStore.getState().setSearch("test query");
    expect(useUiStore.getState().search).toBe("test query");
  });

  it("should update status", () => {
    useUiStore.getState().setStatus("active" as any);
    expect(useUiStore.getState().status).toBe("active");
  });

  it("should update instrument", () => {
    useUiStore.getState().setInstrument("EURUSD");
    expect(useUiStore.getState().instrument).toBe("EURUSD");
  });

  it("should update broker", () => {
    useUiStore.getState().setBroker("Oanda");
    expect(useUiStore.getState().broker).toBe("Oanda");
  });

  it("should update selectedProjectId", () => {
    useUiStore.getState().setSelectedProjectId(42);
    expect(useUiStore.getState().selectedProjectId).toBe(42);
  });

  describe("mutually exclusive views", () => {
    beforeEach(() => {
      // Set some initial values to test that they are cleared
      useUiStore.setState({
        folderId: 1,
        collectionId: 2,
        tagId: 3,
        duplicates: true,
        recent: true,
        orphans: true,
        projectsView: true,
        selectedProjectId: 4,
      });
    });

    it("should set folderId and clear other mutually exclusive views", () => {
      useUiStore.getState().setFolderId(10);
      const state = useUiStore.getState();
      expect(state.folderId).toBe(10);
      expect(state.collectionId).toBeNull();
      expect(state.tagId).toBeNull();
      expect(state.duplicates).toBe(false);
      expect(state.recent).toBe(false);
      expect(state.orphans).toBe(false);
      expect(state.projectsView).toBe(false);
      expect(state.selectedProjectId).toBeNull();
    });

    it("should set collectionId and clear other mutually exclusive views", () => {
      useUiStore.getState().setCollectionId(20);
      const state = useUiStore.getState();
      expect(state.collectionId).toBe(20);
      expect(state.folderId).toBeNull();
      expect(state.tagId).toBeNull();
      expect(state.duplicates).toBe(false);
      expect(state.recent).toBe(false);
      expect(state.orphans).toBe(false);
      expect(state.projectsView).toBe(false);
      expect(state.selectedProjectId).toBeNull();
    });

    it("should set tagId and clear other mutually exclusive views", () => {
      useUiStore.getState().setTagId(30);
      const state = useUiStore.getState();
      expect(state.tagId).toBe(30);
      expect(state.folderId).toBeNull();
      expect(state.collectionId).toBeNull();
      expect(state.duplicates).toBe(false);
      expect(state.recent).toBe(false);
      expect(state.orphans).toBe(false);
      expect(state.projectsView).toBe(false);
      expect(state.selectedProjectId).toBeNull();
    });

    it("should set duplicates and clear other mutually exclusive views", () => {
      useUiStore.getState().setDuplicates(true);
      const state = useUiStore.getState();
      expect(state.duplicates).toBe(true);
      expect(state.folderId).toBeNull();
      expect(state.collectionId).toBeNull();
      expect(state.tagId).toBeNull();
      expect(state.recent).toBe(false);
      expect(state.orphans).toBe(false);
      expect(state.projectsView).toBe(false);
      expect(state.selectedProjectId).toBeNull();
    });

    it("should set recent and clear other mutually exclusive views", () => {
      useUiStore.getState().setRecent(true);
      const state = useUiStore.getState();
      expect(state.recent).toBe(true);
      expect(state.folderId).toBeNull();
      expect(state.collectionId).toBeNull();
      expect(state.tagId).toBeNull();
      expect(state.duplicates).toBe(false);
      expect(state.orphans).toBe(false);
      expect(state.projectsView).toBe(false);
      expect(state.selectedProjectId).toBeNull();
    });

    it("should set orphans and clear other mutually exclusive views", () => {
      useUiStore.getState().setOrphans(true);
      const state = useUiStore.getState();
      expect(state.orphans).toBe(true);
      expect(state.folderId).toBeNull();
      expect(state.collectionId).toBeNull();
      expect(state.tagId).toBeNull();
      expect(state.duplicates).toBe(false);
      expect(state.recent).toBe(false);
      expect(state.projectsView).toBe(false);
      expect(state.selectedProjectId).toBeNull();
    });

    it("should set projectsView and clear other mutually exclusive views", () => {
      useUiStore.getState().setProjectsView(true);
      const state = useUiStore.getState();
      expect(state.projectsView).toBe(true);
      expect(state.folderId).toBeNull();
      expect(state.collectionId).toBeNull();
      expect(state.tagId).toBeNull();
      expect(state.duplicates).toBe(false);
      expect(state.recent).toBe(false);
      expect(state.orphans).toBe(false);
      expect(state.selectedProjectId).toBeNull();
    });
  });
});
