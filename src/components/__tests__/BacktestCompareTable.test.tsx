import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { BacktestComparison } from "../../types";
import { BacktestCompareTable } from "../BacktestCompareTable";

const comparison: BacktestComparison = {
  columns: [
    {
      result_id: 1,
      label: "test · EURUSD",
      imported_at: 1,
      symbol: "EURUSD",
      timeframe: "M15",
      strategy_name: null,
      project_name: null,
      verdict: "PENDING",
      fitness_is: null,
      fitness_fs: null,
      fitness_oos: null,
    },
    {
      result_id: 2,
      label: "test · EURUSD",
      imported_at: 2,
      symbol: "EURUSD",
      timeframe: "M15",
      strategy_name: "Mi Estrategia",
      project_name: null,
      verdict: "APPROVED",
      fitness_is: 0.91,
      fitness_fs: 0.95,
      fitness_oos: 0.92,
    },
  ],
  rows: [
    {
      metric_key: "NET_PROFIT",
      label: "Beneficio neto total",
      cells: [
        { value: 500, raw: "500", is_good: null, meets_target: null, meets_criterion: null },
        { value: 1200, raw: "1200", is_good: false, meets_target: null, meets_criterion: null },
      ],
      best_index: 1,
      sqx_criterion: null,
    },
    {
      metric_key: "PROFIT_FACTOR",
      label: "Factor de beneficio",
      cells: [
        { value: 1.1, raw: "1.1", is_good: null, meets_target: false, meets_criterion: false },
        { value: 1.8, raw: "1.8", is_good: null, meets_target: true, meets_criterion: true },
      ],
      best_index: 1,
      sqx_criterion: "ProfitFactor > 1.5",
    },
  ],
  targets: [{ metric_key: "PROFIT_FACTOR", operator: ">", value: 1.5 }],
  sqx_strategies: [],
};

describe("BacktestCompareTable", () => {
  it("renderiza las métricas y resalta el mejor valor", () => {
    render(
      <BacktestCompareTable
        comparison={comparison}
        loading={false}
        onMark={() => {}}
        onSetTarget={() => {}}
        onRemoveTarget={() => {}}
      />,
    );
    expect(screen.getByText("Beneficio neto total")).toBeInTheDocument();
    expect(screen.getByText("Factor de beneficio")).toBeInTheDocument();
    expect(screen.getByText("Mi Estrategia")).toBeInTheDocument();
    // El mejor valor de NET_PROFIT (1200) aparece resaltado.
    const best = screen.getByTitle("1200");
    expect(best).toBeInTheDocument();
  });

  it("muestra el objetivo definido por el usuario", () => {
    render(
      <BacktestCompareTable
        comparison={comparison}
        loading={false}
        onMark={() => {}}
        onSetTarget={() => {}}
        onRemoveTarget={() => {}}
      />,
    );
    expect(screen.getByText("> 1,5")).toBeInTheDocument();
  });

  it("notifica al marcar una métrica como buena/mala", () => {
    const onMark = vi.fn();
    render(
      <BacktestCompareTable
        comparison={comparison}
        loading={false}
        onMark={onMark}
        onSetTarget={() => {}}
        onRemoveTarget={() => {}}
      />,
    );
    const buttons = screen.getAllByTitle("Marcar como bueno");
    // Fila PROFIT_FACTOR, columna 2 (result_id 2).
    fireEvent.click(buttons[3]);
    expect(onMark).toHaveBeenCalledWith(2, "PROFIT_FACTOR", true);
  });

  it("muestra el fitness SQX de la estrategia vinculada", () => {
    render(
      <BacktestCompareTable
        comparison={comparison}
        loading={false}
        onMark={() => {}}
        onSetTarget={() => {}}
        onRemoveTarget={() => {}}
      />,
    );
    // Segundo reporte vinculado a una estrategia con fitness IS 0.91.
    expect(screen.getByText(/SQX.*IS 0,91/)).toBeInTheDocument();
    expect(screen.getByText(/OOS 0,92/)).toBeInTheDocument();
  });

  it("muestra el criterio SQX de la fila y su evaluación", () => {
    render(
      <BacktestCompareTable
        comparison={comparison}
        loading={false}
        onMark={() => {}}
        onSetTarget={() => {}}
        onRemoveTarget={() => {}}
      />,
    );
    expect(screen.getByText(/SQX: ProfitFactor > 1\.5/)).toBeInTheDocument();
    expect(screen.getByLabelText("cumple criterio SQX")).toBeInTheDocument();
    expect(screen.getByLabelText("no cumple criterio SQX")).toBeInTheDocument();
  });

  it("muestra un aviso cuando no hay columnas", () => {
    render(
      <BacktestCompareTable
        comparison={{ columns: [], rows: [], targets: [], sqx_strategies: [] }}
        loading={false}
        onMark={() => {}}
        onSetTarget={() => {}}
        onRemoveTarget={() => {}}
      />,
    );
    expect(
      screen.getByText(/Pulsa el icono de balanza de un reporte para añadirlo/),
    ).toBeInTheDocument();
  });
});