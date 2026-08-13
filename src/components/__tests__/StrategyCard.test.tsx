import { DndContext } from "@dnd-kit/core";
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { Strategy } from "../../types";
import { StrategyCard } from "../StrategyCard";

const base: Strategy = {
  id: 1,
  file_path: "C:\\SQX\\Generated\\strategy_001.xml",
  file_name: "strategy_001.xml",
  display_name: "Strategy 001",
  symbol: "XAUUSD",
  timeframe: "H4",
  direction: "LONG",
  status: "UNORGANIZED",
  file_hash: "deadbeef",
  file_size: 2048,
  created_at: 0,
  updated_at: 0,
  last_seen_at: 0,
};

describe("StrategyCard", () => {
  const renderCard = (strategy: Strategy) =>
    render(
      <DndContext>
        <StrategyCard strategy={strategy} />
      </DndContext>,
    );

  it("muestra nombre, metadatos y estado", () => {
    renderCard(base);

    expect(screen.getByText("Strategy 001")).toBeInTheDocument();
    expect(screen.getByText("XAUUSD · H4 · Long")).toBeInTheDocument();
    expect(screen.getByText("UNORGANIZED")).toBeInTheDocument();
    expect(screen.getByText(base.file_path)).toBeInTheDocument();
  });

  it("muestra tamaño en formato legible", () => {
    renderCard(base);
    expect(screen.getByText("2.0 KB")).toBeInTheDocument();
  });

  it("oculta la línea de metadatos cuando no hay symbol/timeframe/direction", () => {
    renderCard({ ...base, symbol: null, timeframe: null, direction: null });
    expect(screen.queryByText(/· H4/)).not.toBeInTheDocument();
  });
});