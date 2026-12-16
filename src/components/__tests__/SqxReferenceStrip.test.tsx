import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { SqxStrategyReference } from "../../types";
import { SqxReferenceStrip } from "../SqxReferenceStrip";

const strategies: SqxStrategyReference[] = [
  {
    strategy_id: 3,
    strategy_name: "EMA XAU",
    fitness_is: 0.91453,
    fitness_fs: 0.954218,
    fitness_oos: 0.920228,
    metrics: [
      {
        key: "RECOVERY_FACTOR",
        label: "Factor de recuperación",
        value: 47.87,
        raw: "47.87",
      },
      { key: "SQX_TotalMFE", label: "SQX_TotalMFE", value: 38523.15, raw: "38523.15" },
      { key: "SQX_UlcerIndex", label: "SQX_UlcerIndex", value: 0.55, raw: "0.55" },
    ],
  },
];

describe("SqxReferenceStrip", () => {
  it("no renderiza nada sin estrategias", () => {
    const { container } = render(<SqxReferenceStrip strategies={[]} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("muestra fitness y recovery factor de la estrategia", () => {
    render(<SqxReferenceStrip strategies={strategies} />);
    expect(screen.getByText("EMA XAU")).toBeInTheDocument();
    expect(screen.getByText(/IS 0,915/)).toBeInTheDocument();
    expect(screen.getByText(/OOS 0,92/)).toBeInTheDocument();
    expect(screen.getByText("47.87")).toBeInTheDocument();
  });

  it("despliega el resto de métricas SQX", () => {
    render(<SqxReferenceStrip strategies={strategies} />);
    expect(screen.getByText(/2 métricas SQX más/)).toBeInTheDocument();
  });
});
