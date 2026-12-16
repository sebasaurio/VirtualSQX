import { DndContext } from "@dnd-kit/core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";
import type { Strategy } from "../../types";
import { StrategyCard } from "../StrategyCard";

const queryClient = new QueryClient({
  defaultOptions: { queries: { retry: false } },
});

const base: Strategy = {
  id: 1,
  file_path: "C:\\SQX\\Generated\\strategy_001.xml",
  file_name: "strategy_001.xml",
  display_name: "Strategy 001",
  symbol: "XAUUSD",
  timeframe: "H4",
  direction: "LONG",
  instrument: "US100_NASDAQ_exness",
  broker: "Exness",
  instrument_name: "USA 100 Technical Index",
  instrument_base: "USATECHIDXUSD",
  engine: "MetaTrader5 (hedged)",
  entry_indicators: "TrueRange",
  exit_indicators: "BollingerBands",
  money_management: "FixedSize",
  lot_size: 0.1,
  global_sl: 0,
  global_pt: 0,
  logic_blocks: ["EnterAtStop", "TrueRange"],
  fitness_is: null,
  fitness_fs: null,
  fitness_oos: null,
  sqx_metrics: [],
  status: "UNORGANIZED",
  file_hash: "deadbeef",
  file_size: 2048,
  created_at: 0,
  updated_at: 0,
  last_seen_at: 0,
  notes: "",
};

describe("StrategyCard", () => {
  const wrap = (node: ReactNode) => (
    <QueryClientProvider client={queryClient}>
      <DndContext>{node}</DndContext>
    </QueryClientProvider>
  );

  const renderCard = (strategy: Strategy) => render(wrap(<StrategyCard strategy={strategy} tags={[]} allTags={[]} />));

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

  it("muestra los tags de la estrategia", () => {
    render(
      wrap(<StrategyCard strategy={base} tags={["martingale", "grid"]} allTags={[]} />),
    );
    expect(screen.getByText("#martingale")).toBeInTheDocument();
    expect(screen.getByText("#grid")).toBeInTheDocument();
  });

  it("cambia de estado desde el dropdown", async () => {
    const user = userEvent.setup();
    const onSetStatus = vi.fn();
    render(
      wrap(
        <StrategyCard strategy={base} tags={[]} allTags={[]} onSetStatus={onSetStatus} />,
      ),
    );

    await user.click(screen.getByTitle("Cambiar estado"));
    await user.click(screen.getByRole("button", { name: /VALIDATED/ }));
    expect(onSetStatus).toHaveBeenCalledWith("VALIDATED");
  });
});