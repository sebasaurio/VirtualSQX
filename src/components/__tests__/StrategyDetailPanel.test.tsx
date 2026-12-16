import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";
import type { StrategyListItem } from "../../types";
import { StrategyDetailPanel } from "../StrategyDetailPanel";

const queryClient = new QueryClient({
  defaultOptions: { queries: { retry: false } },
});

function makeItem(overrides: Partial<StrategyListItem["strategy"]> = {}): StrategyListItem {
  return {
    strategy: {
      id: 1,
      file_path: "C:\\SQX\\s.sqx",
      file_name: "s.sqx",
      display_name: "Strategy",
      symbol: "XAUUSD",
      timeframe: "H4",
      direction: "LONG",
      instrument: null,
      broker: null,
      instrument_name: null,
      instrument_base: null,
      engine: null,
      entry_indicators: null,
      exit_indicators: null,
      money_management: null,
      lot_size: null,
      global_sl: null,
      global_pt: null,
      logic_blocks: [],
      fitness_is: null,
      fitness_fs: null,
      fitness_oos: null,
      sqx_metrics: [],
      status: "UNORGANIZED",
      file_hash: null,
      file_size: null,
      created_at: 0,
      updated_at: 0,
      last_seen_at: 0,
      notes: "",
      ...overrides,
    },
    folder_id: null,
    tags: [],
  };
}

const noop = vi.fn();

function renderPanel(item: StrategyListItem) {
  const wrap = (node: ReactNode) => (
    <QueryClientProvider client={queryClient}>{node}</QueryClientProvider>
  );
  render(
    wrap(
      <StrategyDetailPanel
        item={item}
        onClose={noop}
        onSetStatus={noop}
        onAddTag={noop}
        onRemoveTag={noop}
        onSetNotes={noop}
        onOpenFile={noop}
        onRevealFile={noop}
      />,
    ),
  );
}

describe("StrategyDetailPanel", () => {
  it("muestra el fitness SQX cuando la estrategia lo trae", () => {
    renderPanel(
      makeItem({ fitness_is: 0.91453, fitness_fs: 0.954218, fitness_oos: 0.920228 }),
    );
    expect(screen.getByText("Fitness SQX")).toBeInTheDocument();
    expect(screen.getByText(/IS 0,915/)).toBeInTheDocument();
    expect(screen.getByText(/OOS 0,92/)).toBeInTheDocument();
  });

  it("oculta el fitness SQX cuando no hay datos", () => {
    renderPanel(makeItem());
    expect(screen.queryByText("Fitness SQX")).not.toBeInTheDocument();
  });
});
