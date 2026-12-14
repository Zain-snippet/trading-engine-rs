import { useMemo, useState } from 'react';
import { useSnapshot } from '@/hooks/useSnapshot';
import { sendControl, type ControlCommand } from '@/lib/apiClient';
import {
  Zap,
  RefreshCw,
  Activity,
  Layers,
  AlertTriangle,
  CheckCircle2,
  Pause,
  Play,
  Square,
  ShieldAlert,
  type LucideIcon,
} from 'lucide-react';

const WORKING_STATUSES = ['prepared', 'submitting', 'unknown', 'new', 'partially_filled'];

/** Maps an exchange order status to a pill style. */
function statusClass(status: string): string {
  switch (status) {
    case 'filled':
      return 'text-obsidian-cyan border-obsidian-cyan/40 bg-obsidian-cyan/10';
    case 'partially_filled':
      return 'text-obsidian-cyan border-obsidian-cyan/30 bg-obsidian-cyan/5';
    case 'new':
      return 'text-obsidian-white/80 border-obsidian-border bg-obsidian-surface/60';
    case 'prepared':
    case 'submitting':
      return 'text-obsidian-white/60 border-obsidian-border bg-obsidian-surface/40';
    case 'rejected':
      return 'text-obsidian-copper border-obsidian-copper/50 bg-obsidian-copper/15';
    case 'canceled':
    case 'expired':
    case 'expired_in_match':
      return 'text-obsidian-copper border-obsidian-copper/40 bg-obsidian-copper/10';
    default:
      return 'text-obsidian-white/70 border-obsidian-border bg-obsidian-surface/40';
  }
}

function sideClass(side: string): string {
  return side.toUpperCase() === 'BUY' ? 'text-obsidian-cyan' : 'text-obsidian-copper';
}

function numeric(value: string | undefined): number {
  const parsed = Number(value ?? '');
  return Number.isFinite(parsed) ? parsed : 0;
}

function formatQty(value: string | undefined): string {
  if (value === undefined || value === '') return '—';
  const parsed = Number(value);
  return Number.isFinite(parsed)
    ? parsed.toLocaleString(undefined, { maximumFractionDigits: 8 })
    : value;
}

function formatQuote(value: string | undefined): string {
  const parsed = Number(value ?? '');
  return Number.isFinite(parsed)
    ? `$${parsed.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`
    : '—';
}

/** Renders an epoch-millisecond string as a UTC wall clock, or a placeholder. */
function formatTime(value: string | null | undefined): string {
  if (!value) return '--:--:--';
  const ms = Number(value);
  if (!Number.isFinite(ms)) return '--:--:--';
  const date = new Date(ms);
  return Number.isNaN(date.getTime()) ? '--:--:--' : date.toISOString().slice(11, 19);
}

interface ControlBarProps {
  paused: boolean;
  killed: boolean;
  stopRequested: boolean;
  lifecycle: string;
  monitoringSource: string;
}

/** Operator controls wired to the authenticated `/api/control/*` routes. */
function ControlBar({ paused, killed, stopRequested, lifecycle, monitoringSource }: ControlBarProps) {
  const [pending, setPending] = useState<ControlCommand | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  const run = async (command: ControlCommand) => {
    setPending(command);
    setMessage(null);
    const result = await sendControl(command);
    setPending(null);
    setMessage(result.ok ? `${command}: accepted` : `${command}: ${result.message ?? 'failed'}`);
  };

  const buttons: {
    command: ControlCommand;
    label: string;
    Icon: LucideIcon;
    active: boolean;
    danger?: boolean;
  }[] = [
    { command: 'pause', label: 'Pause', Icon: Pause, active: paused },
    {
      command: 'resume',
      label: 'Resume',
      Icon: Play,
      active: !paused && !killed && !stopRequested && lifecycle === 'active',
    },
    { command: 'stop', label: 'Stop', Icon: Square, active: stopRequested },
    { command: 'kill', label: 'Kill', Icon: ShieldAlert, active: killed, danger: true },
  ];

  return (
    <div className="bento-card p-3 flex flex-wrap items-center gap-2">
      <span className="text-[10px] uppercase tracking-wider text-obsidian-white/50 mr-1">Controls</span>
      {buttons.map(({ command, label, Icon, active, danger }) => (
        <button
          key={command}
          onClick={() => run(command)}
          disabled={pending !== null}
          className={`flex items-center gap-1.5 rounded border px-2.5 py-1 text-xs font-bold transition disabled:opacity-50 ${
            active
              ? danger
                ? 'border-red-500/60 text-red-400 bg-red-500/10'
                : 'border-obsidian-copper/60 text-obsidian-copper bg-obsidian-copper/10'
              : 'border-obsidian-border text-obsidian-white/70 hover:text-obsidian-white hover:bg-obsidian-border'
          }`}
        >
          <Icon size={12} /> {label}
          {pending === command && <RefreshCw size={10} className="animate-spin" />}
        </button>
      ))}
      <span className="text-[10px] font-mono text-obsidian-white/40 ml-auto">
        lifecycle: {lifecycle} · source: {monitoringSource}
      </span>
      {message && (
        <span className="text-[10px] font-mono text-obsidian-white/60 w-full">{message}</span>
      )}
    </div>
  );
}

export default function Terminal() {
  const { snapshot, loading, error } = useSnapshot();

  const orders = useMemo(() => snapshot?.exchange.orders ?? [], [snapshot]);
  const positions = snapshot?.positions ?? [];
  const discrepancies = snapshot?.exchange.discrepancies ?? [];
  const untracked = snapshot?.exchange.untracked_open_orders ?? [];
  const closed = snapshot?.closed_trades ?? { count: 0, realized_pnl: 0, wins: 0, losses: 0 };
  const controls = snapshot?.controls ?? { paused: false, killed: false, stop_requested: false };
  const environment = snapshot?.environment ?? 'spot_testnet';
  const lifecycle = snapshot?.server?.lifecycle ?? 'unknown';
  const monitoringSource = snapshot?.server?.monitoring_source ?? 'unknown';

  const summary = useMemo(() => {
    const working = orders.filter((order) => WORKING_STATUSES.includes(order.status)).length;
    const filled = orders.filter((order) => order.status === 'filled').length;
    const flagged = orders.filter(
      (order) => order.status === 'rejected' || order.status === 'expired_in_match',
    ).length;
    const executedNotional = orders.reduce(
      (total, order) => total + numeric(order.cumulative_quote_quantity),
      0,
    );
    const maxNotional = orders.reduce(
      (max, order) => Math.max(max, numeric(order.cumulative_quote_quantity)),
      0,
    );
    return { working, filled, flagged, executedNotional, maxNotional };
  }, [orders]);

  const tradeTape = useMemo(() => [...orders].reverse(), [orders]);

  const barOrders = useMemo(
    () =>
      [...orders]
        .filter((order) => numeric(order.cumulative_quote_quantity) > 0)
        .sort(
          (left, right) =>
            numeric(right.cumulative_quote_quantity) - numeric(left.cumulative_quote_quantity),
        )
        .slice(0, 8),
    [orders],
  );

  if (loading) {
    return (
      <div className="flex h-screen flex-col items-center justify-center text-obsidian-white/50">
        <div className="animate-spin rounded-full h-8 w-8 border-b-2 border-obsidian-cyan mb-4" />
        <p className="text-sm font-mono">Loading engine snapshot…</p>
      </div>
    );
  }

  if (error) {
    return (
      <div className="bento-card p-6 text-center">
        <RefreshCw size={32} className="mx-auto mb-3 text-obsidian-copper" />
        <h3 className="text-sm font-sora font-bold text-obsidian-white mb-1">Snapshot unavailable</h3>
        <p className="text-xs text-obsidian-white/60 font-mono">{error}</p>
      </div>
    );
  }

  const statusText = controls.killed
    ? 'KILLED'
    : controls.paused
      ? 'PAUSED'
      : controls.stop_requested
        ? 'STOPPING'
        : 'LIVE';

  return (
    <div className="space-y-4">
      <ControlBar
        paused={controls.paused}
        killed={controls.killed}
        stopRequested={controls.stop_requested}
        lifecycle={lifecycle}
        monitoringSource={monitoringSource}
      />
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-lg font-sora font-bold tracking-tight">
          Live Execution &amp; Matching Terminal
        </h2>
        <div className="flex flex-wrap items-center gap-2 text-xs text-obsidian-white/50">
          <span
            className={`flex items-center gap-1 ${controls.paused || controls.killed ? 'text-obsidian-copper' : 'text-obsidian-cyan'}`}
          >
            <Zap size={10} /> {statusText}
          </span>
          <span className="w-px h-4 bg-obsidian-border"></span>
          <span>{environment}</span>
          <span className="w-px h-4 bg-obsidian-border"></span>
          <span className="font-mono">{positions.length} positions</span>
          <span className="w-px h-4 bg-obsidian-border"></span>
          <span className="font-mono">{summary.working} working</span>
          <span className="w-px h-4 bg-obsidian-border"></span>
          <span className="font-mono text-obsidian-white/70">
            realized {closed.realized_pnl >= 0 ? '+' : ''}${closed.realized_pnl.toFixed(2)}
          </span>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* Left: order ticket (operator-only) + live execution summary */}
        <div className="lg:col-span-4 space-y-4">
          <div className="bento-card p-4">
            <h3 className="text-sm font-sora font-bold mb-3 flex items-center gap-2 text-obsidian-white/80">
              Order Ticket
            </h3>
            <div className="space-y-3">
              <div className="flex gap-1 bg-obsidian-surface rounded border border-obsidian-border p-1">
                {['Limit', 'Market', 'IOC', 'FOK'].map((type) => (
                  <button
                    key={type}
                    className="px-2 py-1 text-xs font-bold rounded text-obsidian-white/70 hover:text-obsidian-white hover:bg-obsidian-border transition"
                  >
                    {type}
                  </button>
                ))}
              </div>
              <div>
                <label className="text-xs text-obsidian-white/50 uppercase tracking-wider block mb-1">
                  Price Offset (bps)
                </label>
                <input
                  type="range"
                  min="-50"
                  max="50"
                  defaultValue="0"
                  className="w-full accent-obsidian-copper"
                />
                <div className="flex justify-between text-xs text-obsidian-white/50 mt-1">
                  <span>-50 bps</span>
                  <span className="font-mono text-obsidian-cyan">0 bps</span>
                  <span>+50 bps</span>
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="text-xs text-obsidian-white/50 uppercase tracking-wider block mb-1">
                    Size
                  </label>
                  <input
                    type="number"
                    step="0.001"
                    className="w-full bg-obsidian-surface border border-obsidian-border rounded px-2 py-1 text-sm font-mono text-obsidian-white outline-none focus:border-obsidian-copper"
                    placeholder="0.000"
                  />
                </div>
                <div>
                  <label className="text-xs text-obsidian-white/50 uppercase tracking-wider block mb-1">
                    Fee
                  </label>
                  <div className="text-sm font-mono text-obsidian-white/70">~0.01%</div>
                </div>
              </div>
              <button
                disabled
                className="w-full flex items-center justify-center gap-2 py-2 rounded bg-obsidian-copper text-obsidian-surface font-bold text-sm opacity-50 cursor-not-allowed"
              >
                <Zap size={14} /> SUBMIT ORDER
              </button>
              <p className="text-[10px] text-obsidian-white/40 font-mono text-center mt-2">
                Order submission is operator-only via Rust CLI
              </p>
            </div>
          </div>

          <div className="bento-card p-4">
            <h3 className="text-sm font-sora font-bold mb-3 flex items-center gap-2 text-obsidian-white/80">
              <Activity size={14} /> Execution Summary
            </h3>
            <div className="grid grid-cols-2 gap-2 text-center">
              {[
                { label: 'Tracked', value: orders.length },
                { label: 'Working', value: summary.working },
                { label: 'Filled', value: summary.filled },
                { label: 'Flagged', value: summary.flagged },
              ].map((item) => (
                <div key={item.label} className="rounded border border-obsidian-border/40 p-2">
                  <div className="text-[10px] uppercase tracking-wider text-obsidian-white/50">
                    {item.label}
                  </div>
                  <div className="text-lg font-mono font-bold text-obsidian-white tabular-nums">
                    {item.value}
                  </div>
                </div>
              ))}
            </div>
            <div className="mt-3 pt-3 border-t border-obsidian-border/30 flex items-center justify-between">
              <span className="text-[10px] uppercase tracking-wider text-obsidian-white/50">
                Executed Notional
              </span>
              <span className="text-sm font-mono font-bold text-obsidian-cyan tabular-nums">
                {formatQuote(summary.executedNotional.toString())}
              </span>
            </div>
          </div>
        </div>

        {/* Middle: live positions and order notional breakdown */}
        <div className="lg:col-span-5 space-y-4">
          <div className="bento-card p-4 h-96">
            <div className="flex items-center justify-between mb-3">
              <h3 className="text-sm font-sora font-bold text-obsidian-white/80">Open Positions</h3>
              <span className="text-[10px] font-bold uppercase text-obsidian-white/50">
                {positions.length}
              </span>
            </div>
            {positions.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-obsidian-white/40 text-sm">
                <CheckCircle2 size={24} className="mb-2 opacity-50" />
                <p>No open positions</p>
              </div>
            ) : (
              <div className="space-y-2 text-xs font-mono overflow-y-auto max-h-[calc(100%-3rem)]">
                {positions.map((position) => (
                  <div
                    key={position.symbol}
                    className="flex justify-between items-center p-2 rounded border border-obsidian-border bg-obsidian-surface/50"
                  >
                    <div>
                      <div className="text-obsidian-white font-bold">{position.symbol}</div>
                      <div className="text-[10px] text-obsidian-white/50 uppercase tracking-wider">
                        {formatTime(position.entry_time ? String(Date.parse(position.entry_time)) : null)}
                      </div>
                    </div>
                    <div className="text-right tabular-nums">
                      <div className="text-obsidian-white/70">qty {position.quantity.toFixed(4)}</div>
                      <div className="text-obsidian-white">
                        entry ${position.entry_price.toFixed(2)}
                      </div>
                      <div className="text-obsidian-cyan">stop ${position.stop_price.toFixed(2)}</div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="bento-card p-4 h-72">
            <h3 className="text-sm font-sora font-bold mb-3 flex items-center gap-2 text-obsidian-white/80">
              <Layers size={14} /> Executed Notional by Order
            </h3>
            {barOrders.length === 0 ? (
              <div className="h-full flex items-center justify-center text-obsidian-white/30 text-sm">
                No executed notional yet
              </div>
            ) : (
              <div className="space-y-2 overflow-y-auto max-h-[calc(100%-3rem)]">
                {barOrders.map((order) => {
                  const value = numeric(order.cumulative_quote_quantity);
                  const width = summary.maxNotional > 0 ? (value / summary.maxNotional) * 100 : 0;
                  return (
                    <div key={order.client_order_id} className="text-xs font-mono">
                      <div className="flex justify-between text-obsidian-white/60 mb-0.5">
                        <span className="truncate">
                          <span className={sideClass(order.side)}>{order.side}</span>{' '}
                          {order.symbol}
                        </span>
                        <span className="tabular-nums">{formatQuote(order.cumulative_quote_quantity)}</span>
                      </div>
                      <div className="h-1.5 rounded bg-obsidian-surface overflow-hidden">
                        <div
                          className={`h-full ${order.side.toUpperCase() === 'BUY' ? 'bg-obsidian-cyan' : 'bg-obsidian-copper'}`}
                          style={{ width: `${width}%` }}
                        />
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>

        {/* Right: exchange orders, reconciliation, trade tape */}
        <div className="lg:col-span-3 space-y-4">
          <div className="bento-card p-4">
            <div className="flex items-center justify-between mb-3">
              <h3 className="text-sm font-sora font-bold text-obsidian-white/80">Exchange Orders</h3>
              <span className="text-[10px] font-bold uppercase text-obsidian-white/50">
                {orders.length}
              </span>
            </div>
            {orders.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-obsidian-white/40 text-sm py-6">
                <p>No tracked orders</p>
              </div>
            ) : (
              <div className="space-y-1 text-xs overflow-y-auto max-h-72">
                {orders.map((order) => (
                  <div
                    key={order.client_order_id}
                    className="p-1.5 rounded border border-obsidian-border/30 bg-obsidian-surface/30"
                  >
                    <div className="flex justify-between items-center gap-2">
                      <span className={`font-mono font-bold ${sideClass(order.side)}`}>
                        {order.side}
                      </span>
                      <span
                        className={`px-1.5 py-0.5 rounded border text-[9px] uppercase tracking-wider font-bold ${statusClass(order.status)}`}
                      >
                        {order.status.replace(/_/g, ' ')}
                      </span>
                    </div>
                    <div className="flex justify-between items-center gap-2 mt-0.5">
                      <span className="text-[10px] text-obsidian-white/50 truncate">
                        {order.symbol}
                      </span>
                      <span className="text-[10px] text-obsidian-white/60 font-mono tabular-nums">
                        {formatQty(order.executed_quantity)}/{formatQty(order.requested_quantity)}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {untracked.length > 0 && (
            <div className="bento-card p-4 border border-obsidian-copper/50 bg-obsidian-copper/5">
              <h3 className="text-xs font-sora font-bold text-obsidian-copper mb-2 uppercase tracking-wider flex items-center gap-1">
                <AlertTriangle size={12} /> Untracked Orders
              </h3>
              <div className="space-y-1 text-xs font-mono text-obsidian-white/70 max-h-32 overflow-y-auto">
                {untracked.map((id) => (
                  <div key={id} className="truncate">
                    {id}
                  </div>
                ))}
              </div>
            </div>
          )}

          {discrepancies.length > 0 && (
            <div className="bento-card p-4 border border-obsidian-copper/50 bg-obsidian-copper/5">
              <h3 className="text-xs font-sora font-bold text-obsidian-copper mb-2 uppercase tracking-wider flex items-center gap-1">
                <AlertTriangle size={12} /> Reconciliation
              </h3>
              <div className="space-y-1 text-xs font-mono text-obsidian-white/70 max-h-40 overflow-y-auto">
                {discrepancies.map((discrepancy) => (
                  <div key={`${discrepancy.symbol}-${discrepancy.observed_at_ms}`} className="flex justify-between gap-2">
                    <span className="truncate">{discrepancy.symbol}</span>
                    <span className="text-obsidian-copper text-right">{discrepancy.reason}</span>
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="bento-card p-4 h-64">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Trade Tape</h3>
            {tradeTape.length === 0 ? (
              <div className="h-full flex items-center justify-center text-obsidian-white/30 text-sm">
                No activity
              </div>
            ) : (
              <div className="space-y-1.5 text-xs font-mono overflow-y-auto max-h-[calc(100%-3rem)]">
                {tradeTape.map((order) => (
                  <div key={order.client_order_id} className="flex justify-between gap-2 text-obsidian-white/70">
                    <span className="text-obsidian-white/50 tabular-nums">
                      {formatTime(order.signal_candle)}
                    </span>
                    <span className={sideClass(order.side)}>{order.side}</span>
                    <span className="text-right tabular-nums">
                      {formatQty(order.executed_quantity)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
