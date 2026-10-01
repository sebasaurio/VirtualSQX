import { performance } from "perf_hooks";

// Mock data
const folderCount = 1000;
const itemCount = 10000;

const folders = [];
for (let i = 0; i < folderCount; i++) {
  folders.push({ id: i, name: `Folder ${i}` });
}

const sortedItems = [];
for (let i = 0; i < itemCount; i++) {
  sortedItems.push({
    folder_id: i % folderCount,
    strategy: {
      display_name: `Strategy ${i}`,
      symbol: "EURUSD",
      timeframe: "H1",
      direction: "LONG",
      instrument: "Forex",
      instrument_name: "Euro vs US Dollar",
      broker: "Broker X",
      engine: "Engine Y",
      entry_indicators: "RSI",
      exit_indicators: "MACD",
      money_management: "Fixed Risk",
      lot_size: 0.1,
      logic_blocks: ["A", "B", "C"],
      status: "ACTIVE",
      notes: "Test notes"
    },
    tags: ["tag1", "tag2"]
  });
}

const STATUS_META = {
  ACTIVE: { label: "Active" }
};

// Original implementation
function originalExport() {
  const rows = sortedItems.map((item) => ({
    nombre: item.strategy.display_name,
    simbolo: item.strategy.symbol ?? "",
    timeframe: item.strategy.timeframe ?? "",
    direccion: item.strategy.direction ?? "",
    instrumento: item.strategy.instrument ?? "",
    instrumento_nombre: item.strategy.instrument_name ?? "",
    broker: item.strategy.broker ?? "",
    motor: item.strategy.engine ?? "",
    entradas: item.strategy.entry_indicators ?? "",
    salidas: item.strategy.exit_indicators ?? "",
    gestion: item.strategy.money_management ?? "",
    lote: item.strategy.lot_size?.toString() ?? "",
    bloques: item.strategy.logic_blocks.join(" | "),
    estado: STATUS_META[item.strategy.status]?.label ?? item.strategy.status,
    carpeta:
      item.folder_id == null
        ? "Unorganized"
        : (folders.find((f) => f.id === item.folder_id)?.name ?? ""),
    tags: item.tags.join(" | "),
    notas: item.strategy.notes,
  }));
  return rows;
}

// Optimized implementation
function optimizedExport() {
  const folderMap = new Map();
  for (const f of folders) {
    folderMap.set(f.id, f.name);
  }

  const rows = sortedItems.map((item) => ({
    nombre: item.strategy.display_name,
    simbolo: item.strategy.symbol ?? "",
    timeframe: item.strategy.timeframe ?? "",
    direccion: item.strategy.direction ?? "",
    instrumento: item.strategy.instrument ?? "",
    instrumento_nombre: item.strategy.instrument_name ?? "",
    broker: item.strategy.broker ?? "",
    motor: item.strategy.engine ?? "",
    entradas: item.strategy.entry_indicators ?? "",
    salidas: item.strategy.exit_indicators ?? "",
    gestion: item.strategy.money_management ?? "",
    lote: item.strategy.lot_size?.toString() ?? "",
    bloques: item.strategy.logic_blocks.join(" | "),
    estado: STATUS_META[item.strategy.status]?.label ?? item.strategy.status,
    carpeta:
      item.folder_id == null
        ? "Unorganized"
        : (folderMap.get(item.folder_id) ?? ""),
    tags: item.tags.join(" | "),
    notas: item.strategy.notes,
  }));
  return rows;
}

// Warmup
for (let i = 0; i < 10; i++) {
  originalExport();
  optimizedExport();
}

let start = performance.now();
for (let i = 0; i < 50; i++) {
  originalExport();
}
const origTime = performance.now() - start;

start = performance.now();
for (let i = 0; i < 50; i++) {
  optimizedExport();
}
const optTime = performance.now() - start;

console.log(`Original time: ${origTime.toFixed(2)}ms`);
console.log(`Optimized time: ${optTime.toFixed(2)}ms`);
console.log(`Improvement: ${((origTime - optTime) / origTime * 100).toFixed(2)}% faster`);
