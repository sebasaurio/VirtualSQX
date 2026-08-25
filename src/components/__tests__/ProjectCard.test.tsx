import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ProjectListItem } from "../../types";
import { ProjectCard } from "../ProjectCard";

const noop = () => {};

const base: ProjectListItem = {
  project: {
    id: 1,
    folder_id: 1,
    file_path: "D:\\Trading\\CustomProjects\\Nasdaq Projects\\Mine.cfx",
    file_name: "Mine.cfx",
    display_name: "BUILDER - NASDAQ - H4 - BUY",
    sqx_version: "144.2938",
    task_count: 14,
    active_task_count: 10,
    file_hash: "deadbeef",
    file_size: 230692,
    created_at: 0,
    updated_at: 0,
    last_seen_at: 0,
    notes: "",
    is_favorite: false,
  },
  folder_name: "Nasdaq Projects",
  tags: [],
};

const renderCard = (
  props: Partial<React.ComponentProps<typeof ProjectCard>> = {},
) =>
  render(
    <ProjectCard
      item={base}
      onOpen={noop}
      onDuplicate={noop}
      onOpenFile={noop}
      onRevealFile={noop}
      onRemove={noop}
      onToggleFavorite={noop}
      onAddTag={noop}
      onRemoveTag={noop}
      {...props}
    />,
  );

describe("ProjectCard", () => {
  it("muestra nombre, versión, tareas y carpeta", () => {
    renderCard();

    expect(screen.getByText("BUILDER - NASDAQ - H4 - BUY")).toBeInTheDocument();
    expect(screen.getByText("Mine.cfx")).toBeInTheDocument();
    expect(screen.getByText("SQX 144.2938")).toBeInTheDocument();
    expect(screen.getByText("14 tareas / 10 activas")).toBeInTheDocument();
    expect(screen.getByText("Nasdaq Projects")).toBeInTheDocument();
  });

  it("muestra el tamaño en formato legible", () => {
    renderCard();
    expect(screen.getByText("225.3 KB")).toBeInTheDocument();
  });

  it("notifica duplicar y quitar", async () => {
    const user = userEvent.setup();
    const onDuplicate = vi.fn();
    const onRemove = vi.fn();
    window.confirm = vi.fn(() => true);
    renderCard({ onDuplicate, onRemove });

    await user.click(screen.getByTitle("Duplicar proyecto"));
    expect(onDuplicate).toHaveBeenCalledWith(1);

    await user.click(screen.getByTitle("Quitar de la biblioteca (no borra el archivo)"));
    expect(onRemove).toHaveBeenCalledWith(1);
  });

  it("alterna favoritos", async () => {
    const user = userEvent.setup();
    const onToggleFavorite = vi.fn();
    renderCard({ onToggleFavorite });

    await user.click(screen.getByTitle("Marcar como favorito"));
    expect(onToggleFavorite).toHaveBeenCalledWith(1, true);
  });

  it("muestra los tags del proyecto", () => {
    renderCard({ item: { ...base, tags: ["grid", "nasdaq"] } });
    expect(screen.getByText("#grid")).toBeInTheDocument();
    expect(screen.getByText("#nasdaq")).toBeInTheDocument();
  });
});