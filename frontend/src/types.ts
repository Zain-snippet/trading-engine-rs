export type Side = 'buy' | 'sell';
export type OrderType = 'Limit' | 'Market' | 'IOC' | 'FOK';
export type OrderStatus =
  | 'prepared'
  | 'submitting'
  | 'unknown'
  | 'new'
  | 'partially_filled'
  | 'filled'
  | 'canceled'
  | 'rejected'
  | 'expired'
  | 'expired_in_match';
export type Symbol = 'BTC/USDT' | 'ETH/USDT' | 'SOL/USDT';

export interface Order {
  client_order_id: string;
  symbol: string;
  side: string;
  status: OrderStatus;
  requested_quantity: string;
  executed_quantity: string;
  cumulative_quote_quantity: string;
  signal_candle: string | null;
  reason: string | null;
  discrepancy: string | null;
}

export interface Fill {
  trade_id: string;
  qty: string;
  price: string;
  quote_qty: string;
  commission: string;
  commission_asset: string;
  time_ms: number;
}

export interface PersistedPosition {
  symbol: string;
  quantity: number;
  entry_price: number;
  stop_price: number;
  atr: number;
  entry_time: string;
  risk_quote: number;
  client_order_id: string;
  exchange_order_id: string;
}

export interface ClosedTrade {
  symbol: string;
  entry_time: string;
  exit_time: string;
  entry: number;
  exit: number;
  qty: number;
  pnl: number;
  r: number | null;
  reason: string;
}

export interface Snapshot {
  schema_version: number;
  environment: string;
  generated_at: string;
  config_path: string;
  state_path: string;
  journal_path: string;
  halted: boolean;
  controls: { paused: boolean; killed: boolean; stop_requested: boolean };
  risk: { day: string | null; day_start_equity: number | null; paused_day: string | null };
  positions: PersistedPosition[];
  closed_trades: {
    count: number;
    realized_pnl: number;
    wins: number;
    losses: number;
    /** Newest-first slice (up to 50) of the persisted closed-trade journal. */
    recent?: ClosedTrade[];
  };
  exchange: {
    orders: Order[];
    discrepancies: { symbol: string; local_quantity: string; exchange_quantity: string; reason: string; observed_at_ms: number }[];
    untracked_open_orders: string[];
  };
  server: {
    uptime_ms: number;
    protective_mode: string;
    monitoring_source: string;
    lifecycle: string;
  };
}

export interface PriceLevel {
  price: number;
  qty: number;
  side: Side;
  orders: number;
}

export interface TradeTapeEntry {
  time: string;
  symbol: string;
  side: Side;
  price: number;
  qty: number;
  aggressor: Side;
}

export interface LatencyMetric {
  p50: number;
  p95: number;
  p99: number;
  orders_per_sec: number;
}
