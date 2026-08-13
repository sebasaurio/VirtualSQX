export type StrategyStatus =
  | "UNORGANIZED"
  | "CANDIDATE"
  | "REVIEWING"
  | "VALIDATED"
  | "REJECTED"
  | "ARCHIVED";

export type Direction = "LONG" | "SHORT" | "BOTH" | "UNKNOWN";

export interface Strategy {
  id: number;
  file_path: string;
  file_name: string;
  display_name: string;
  symbol: string | null;
  timeframe: string | null;
  direction: Direction | null;
  instrument: string | null;
  broker: string | null;
  status: StrategyStatus;
  file_hash: string | null;
  file_size: number | null;
  created_at: number;
  updated_at: number;
  last_seen_at: number;
  notes: string;
}

export interface SourceFolder {
  id: number;
  path: string;
  name: string;
  recursive: boolean;
  enabled: boolean;
  last_scan_at: number | null;
}

export interface ScanSummary {
  added: number;
  updated: number;
  scanned: number;
}

export interface VirtualFolder {
  id: number;
  name: string;
  parent_id: number | null;
  sort_order: number;
  created_at: number;
}

export interface Collection {
  id: number;
  name: string;
  icon: string | null;
  sort_order: number;
  created_at: number;
}

export interface Tag {
  id: number;
  name: string;
}

export interface StatusCount {
  status: StrategyStatus;
  count: number;
}

export interface FolderCount {
  folder_id: number | null;
  count: number;
}

export interface CollectionCount {
  collection_id: number;
  count: number;
}

export interface LibraryStats {
  total: number;
  by_status: StatusCount[];
}

export interface LibraryFacets {
  instruments: string[];
  brokers: string[];
}

export interface DuplicateGroup {
  hash: string;
  count: number;
  strategies: StrategyListItem[];
}

export type SortKey =
  | "name"
  | "symbol"
  | "timeframe"
  | "status"
  | "created_at"
  | "last_seen_at"
  | "file_size";

export type SortDir = "asc" | "desc";

export interface StrategyListItem {
  strategy: Strategy;
  folder_id: number | null;
  tags: string[];
}

export interface StrategyHistoryEntry {
  id: number;
  strategy_id: number;
  action: string;
  detail: string | null;
  created_at: number;
}