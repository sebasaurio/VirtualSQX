import { describe, expect, it } from "vitest";
import { groupSections } from "../ProjectDetailPanel";

describe("groupSections", () => {
  it("agrupa las etiquetas conocidas por sección y en orden estable", () => {
    const sections = groupSections([
      ["Símbolo", "XAUUSD · H4"],
      ["Motor", "MetaTrader5 (hedged)"],
      ["Gestión de dinero", "FixedSize"],
      ["Ranking", "ReturnDDRatio"],
      ["Broker", "Exness"],
      ["Criterios de aceptación", "ProfitFactor > 1.1"],
      ["Lado de mercado", "long"],
      ["Bloques", "167 activos de 536"],
      ["Pct a pasar", "85"],
    ]);

    expect(sections.map((s) => s.name)).toEqual([
      "Backtest",
      "Dinero y riesgo",
      "Ranking",
      "Criterios",
      "Recursos",
      "Construcción",
      "Optimización",
    ]);

    const backtest = sections.find((s) => s.name === "Backtest")!;
    expect(backtest.items).toEqual([
      ["Símbolo", "XAUUSD · H4"],
      ["Motor", "MetaTrader5 (hedged)"],
    ]);
  });

  it("manda las etiquetas desconocidas a 'Otros' al final", () => {
    const sections = groupSections([
      ["Símbolo", "X · H1"],
      ["Campo raro", "valor"],
    ]);
    const names = sections.map((s) => s.name);
    expect(names).toEqual(["Backtest", "Otros"]);
    expect(sections[1].items).toEqual([["Campo raro", "valor"]]);
  });
});