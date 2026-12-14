import { useMemo, useState } from 'react';
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  CircleSlash,
  Layers,
  Pause,
  Play,
  RefreshCw,
  Search,
  ShieldAlert,
  Square,
  X,
  Zap,
  type LucideIcon,
} from 'lucide-react';
import StatCard from '@/components/ui/StatCard';
import EmptyState from '@/components/ui/EmptyState';
import AnimatedNumber from '@/components/ui/AnimatedNumber';
import { PageSkeleton } from '@/components/ui/Skeleton';
import { useSnapshot } from '@/hooks/useSnapshot';
import { useHealth } from '@/hooks/useHealth';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { useToast } from '@/context/toast';
import {
  cancelOrder,
  placeMarketOrder,
  sendControl,
  type ControlCommand,
} from '@/lib/apiClient';
import { money, signedMoney, shortId, timeAgo } from '@/lib/format';
import { cn } from '@/lib/cn';
import type { Order } from '@/types';

const WORKING_STATUSES = ['prepared', 'submitting', 'unknown', 'new', 'partially_filled'];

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
      return 'text-obsidian-white/65 border-obsidian-border bg-obsidian-surface/40';
    case 'rejected':
    case 'canceled':
    case 'expired':
    case 'expired_in_match':
      return 'text-obsidian-copper border-obsidian-copper/50 bg-obsidian-copper/10';
    default:
      return 'text-obsidian-white/70 border-obsidian-border bg-obsidian-surface/40';
  }
}

function isBuy(order: Order): boolean {
  return order.side.toUpperCase() === 'BUY';
}

function quote(value: string | undefined): string {
  const parsed = Number(value ?? '');
  return Number.isFinite(parsed) ? money(parsed) : '—';
}

const CONTROL_BUTTONS: {
  command: ControlCommand;
  label: string;
  Icon: LucideIcon;
  danger?: boolean;
  confirm?: string;
}[] = [
  { command: 'pause', label: 'Pause', Icon: Pause },
  { command: 'resume', label: 'Resume', Icon: Play },
  { command: 'stop', label: 'Stop', Icon: Square },
  {
    command: 'kill',
    label: 'Kill',
    Icon: ShieldAlert,
    danger: true,
    confirm: 'Kill blocks all new entries until a human clears the marker. Continue?',
  },
];

export default function Terminal() {
  useDocumentTitle('Terminal');
  const { snapshot, loading, error } = useSnapshot();
  const { health } = useHealth();
  const { toast } = useToast();

  const [pending, setPending] = useState<ControlCommand | null>(null);
  const [filter, setFilter] = useState('');
  const [statusFilter, setStatusFilter] = useState<'all' | 'working' | 'closed'>('all');

  const [symbol, setSymbol] = useState('BTC/USDT');
  const [side, setSide] = useState<'BUY' | 'SELL'>('BUY');
  const [quantity, setQuantity] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [cancelling, setCancelling] = useState<string | null>(null);

  const orders = useMemo(() => snapshot?.exchange.orders ?? [], [snapshot]);
  const positions = snapshot?.positions ?? [];
  const discrepancies = snapshot?.exchange.discrepancies ?? [];
  const untracked = snapshot?.exchange.untracked_open_orders ?? [];
  const controls = snapshot?.controls ?? { paused: false, killed: false, stop_requested: false };
  const closed = snapshot?.closed_trades ?? { count: 0, realized_pnl: 0, wins: 0, losses: 0 };
  const lifecycle = snapshot?.server?.lifecycle ?? 'unknown';
  const monitoringSource = snapshot?.server?.monitoring_source ?? 'unknown';
  const executionHosted = health?.execution_hosted ?? false;

  const summary = useMemo(() => {
    const working = orders.filter((order) => WORKING_STATUSES.includes(order.status)).length;
    const filled = orders.filter((order) => order.status === 'filled').length;
    const flagged = orders.filter(
      (order) => order.status === 'rejected' || order.status === 'expired_in_match',
    ).length;
    const executedNotional = orders.reduce(
      (total, order) => total + (Number(order.cumulative_quote_quantity) || 0),
      0,
    );
    const maxNotional = orders.reduce(
      (max, order) => Math.max(max, Number(order.cumulative_quote_quantity) || 0),
      0,
    );
    return { working, filled, flagged, executedNotional, maxNotional };
  }, [orders]);

  const visibleOrders = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    return orders.filter((order) => {
      if (statusFilter === 'working' && !WORKING_STATUSES.includes(order.status)) {
        return false;
      }
      if (statusFilter === 'closed' && WORKING_STATUSES.includes(order.status)) {
        return false;
      }
      if (!needle) {
        return true;
      }
      return (
        order.symbol.toLowerCase().includes(needle) ||
        order.client_order_id.toLowerCase().includes(needle) ||
        order.status.toLowerCase().includes(needle)
      );
    });
  }, [orders, filter, statusFilter]);

  const barOrders = useMemo(
    () =>
      [...orders]
        .filter((order) => Number(order.cumulative_quote_quantity) > 0)
        .sort(
          (left, right) =>
            Number(right.cumulative_quote_quantity) - Number(left.cumulative_quote_quantity),
        )
        .slice(0, 8),
    [orders],
  );

  const run = async (command: ControlCommand, confirmText?: string) => {
    if (confirmText && !window.confirm(confirmText)) {
      return;
    }
    setPending(command);
    const result = await sendControl(command);
    setPending(null);
    if (result.ok) {
      toast({
        tone: 'success',
        title: `${command} accepted`,
        description: 'The control marker is persisted; the engine reads it on its next tick.',
      });
    } else {
      toast({
        tone: 'error',
        title: `${command} refused`,
        description: result.message ?? 'the server rejected the command',
      });
    }
  };

  const submit = async () => {
    const trimmed = quantity.trim();
    if (!trimmed) {
      toast({ tone: 'warning', title: 'Quantity required', description: 'Enter a base-asset quantity.' });
      return;
    }
    setSubmitting(true);
    const result = await placeMarketOrder({ symbol, side, quantity: trimmed });
    setSubmitting(false);

    if (result.ok) {
      setQuantity('');
      toast({
        tone: 'success',
        title: 'Order acknowledged',
        description: `${side} ${trimmed} ${symbol.split('/')[0]} · status ${result.status ?? 'accepted'}. Watch the tracked orders below.`,
      });
      return;
    }
    toast({
      tone: result.httpStatus === 503 ? 'warning' : 'error',
      title: result.httpStatus === 503 ? 'No engine hosted' : 'Order refused',
      description: result.message ?? 'the server rejected the order',
    });
  };

  const cancel = async (id: string) => {
    setCancelling(id);
    const result = await cancelOrder(id);
    setCancelling(null);
    if (result.ok) {
      toast({ tone: 'success', title: 'Cancel requested', description: shortId(id, 16) });
    } else {
      toast({
        tone: result.httpStatus === 503 ? 'warning' : 'error',
        title: result.httpStatus === 503 ? 'No engine hosted' : 'Cancel refused',
        description: result.message ?? 'the server rejected the cancel',
      });
    }
  };

  if (loading && !snapshot) {
    return <PageSkeleton />;
  }

  // Control flags say nothing about whether an engine host exists: with no
  // hold at all this reports the absence of a hold, and the lifecycle pill next
  // to it carries the server's own verdict.
  const controlsText = controls.killed
    ? 'KILLED'
    : controls.paused
      ? 'PAUSED'
      : controls.stop_requested
        ? 'STOPPING'
        : 'NO OPERATOR HOLD';

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold tracking-tight sm:text-2xl">Execution terminal</h1>
          <p className="mt-0.5 text-xs text-obsidian-white/65">
            Orders the engine prepared, submitted and reconciled, plus the raw control markers.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider">
          <span
            className={cn(
              'pill',
              controls.killed
                ? 'border-red-500/50 text-danger'
                : controls.paused || controls.stop_requested
                  ? 'border-obsidian-copper/50 text-obsidian-copper'
                  : 'border-obsidian-border text-obsidian-white/65',
            )}
          >
            <Zap size={10} /> {controlsText}
          </span>
          <span className="pill border-obsidian-border text-obsidian-white/65">{lifecycle}</span>
          <span className="pill border-obsidian-border text-obsidian-white/65">{monitoringSource}</span>
        </div>
      </div>

      {error && (
        <div className="flex items-start gap-2 rounded-md border border-red-500/40 bg-red-500/10 px-3 py-2 text-[11px] text-danger">
          <AlertTriangle size={13} className="mt-0.5 shrink-0" />
          <span>
            Snapshot unavailable: {error}. Values below are from the last successful snapshot.
          </span>
        </div>
      )}

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard
          label="Working orders"
          value={summary.working}
          hint={`${orders.length} tracked in total`}
          icon={<Activity size={15} />}
          tone={summary.working > 0 ? 'copper' : 'default'}
        />
        <StatCard
          label="Filled"
          value={summary.filled}
          hint={`${summary.flagged} rejected or expired in match`}
          icon={<CheckCircle2 size={15} />}
          tone="cyan"
        />
        <StatCard
          label="Executed notional"
          value={<AnimatedNumber value={summary.executedNotional} prefix="$" />}
          hint="Sum of cumulative quote quantity"
          icon={<Layers size={15} />}
        />
        <StatCard
          label="Realized PnL"
          value={
            <AnimatedNumber
              value={closed.realized_pnl}
              prefix={closed.realized_pnl >= 0 ? '+$' : '−$'}
              className={closed.realized_pnl >= 0 ? 'text-obsidian-cyan' : 'text-obsidian-copper'}
            />
          }
          hint={`${closed.count} closed trade${closed.count === 1 ? '' : 's'}`}
          icon={<Activity size={15} />}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div className="space-y-4 xl:col-span-8">
          <div className="bento-card p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-bold">Tracked orders</h2>
              <div className="flex flex-wrap items-center gap-2">
                <div className="relative">
                  <Search
                    size={13}
                    className="pointer-events-none absolute left-2 top-1/2 -translate-y-1/2 text-obsidian-white/65"
                  />
                  <input
                    value={filter}
                    onChange={(event) => setFilter(event.target.value)}
                    placeholder="Filter symbol, id, status"
                    aria-label="Filter orders"
                    className="input h-8 w-52 !py-1 pl-7 text-[11px]"
                  />
                </div>
                <div className="flex rounded-md border border-obsidian-border p-0.5">
                  {(['all', 'working', 'closed'] as const).map((option) => (
                    <button
                      key={option}
                      type="button"
                      onClick={() => setStatusFilter(option)}
                      className={cn(
                        'rounded px-2 py-1 text-[10px] font-bold uppercase tracking-wider transition-colors',
                        statusFilter === option
                          ? 'bg-obsidian-copper/15 text-obsidian-copper'
                          : 'text-obsidian-white/65 hover:text-obsidian-white',
                      )}
                    >
                      {option}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            {visibleOrders.length === 0 ? (
              <EmptyState
                icon={<CircleSlash size={20} />}
                title={orders.length === 0 ? 'No tracked orders' : 'No orders match this filter'}
                description={
                  orders.length === 0
                    ? 'The engine persists an order the moment it prepares one, so this table stays empty until something is submitted.'
                    : 'Clear the filter or switch the status selector to see the rest of the order book.'
                }
                action={
                  filter || statusFilter !== 'all' ? (
                    <button
                      type="button"
                      onClick={() => {
                        setFilter('');
                        setStatusFilter('all');
                      }}
                      className="btn-ghost border border-obsidian-border/70"
                    >
                      <X size={12} /> Reset filters
                    </button>
                  ) : undefined
                }
              />
            ) : (
              <div className="mt-3 overflow-x-auto">
                <table className="w-full min-w-[720px] text-left text-xs">
                  <thead>
                    <tr className="border-b border-obsidian-border/60 text-[10px] uppercase tracking-wider text-obsidian-white/65">
                      <th className="pb-1.5 pr-3 font-semibold">Client id</th>
                      <th className="pb-1.5 pr-3 font-semibold">Symbol</th>
                      <th className="pb-1.5 pr-3 font-semibold">Side</th>
                      <th className="pb-1.5 pr-3 font-semibold">Status</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Executed / req.</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Notional</th>
                      <th className="pb-1.5 text-right font-semibold">Cancel</th>
                    </tr>
                  </thead>
                  <tbody className="font-mono">
                    {visibleOrders.map((order) => (
                      <tr
                        key={order.client_order_id}
                        className="border-b border-obsidian-border/20 transition-colors hover:bg-obsidian-border/20"
                      >
                        <td
                          className="py-2 pr-3 text-obsidian-white/65"
                          title={order.client_order_id}
                        >
                          {shortId(order.client_order_id, 14)}
                        </td>
                        <td className="py-2 pr-3 font-sans font-semibold">{order.symbol}</td>
                        <td
                          className={cn(
                            'py-2 pr-3 font-bold',
                            isBuy(order) ? 'text-obsidian-cyan' : 'text-obsidian-copper',
                          )}
                        >
                          {order.side.toUpperCase()}
                        </td>
                        <td className="py-2 pr-3">
                          <span className={cn('pill', statusClass(order.status))}>
                            {order.status.replace(/_/g, ' ')}
                          </span>
                        </td>
                        <td className="py-2 pr-3 text-right">
                          {order.executed_quantity} / {order.requested_quantity}
                        </td>
                        <td className="py-2 pr-3 text-right">
                          {quote(order.cumulative_quote_quantity)}
                        </td>
                        <td className="py-2 text-right">
                          {WORKING_STATUSES.includes(order.status) ? (
                            <button
                              type="button"
                              onClick={() => void cancel(order.client_order_id)}
                              disabled={cancelling !== null || !executionHosted}
                              title={
                                executionHosted
                                  ? 'Cancel through the hosted engine'
                                  : 'No hosted engine: cancels answer 503'
                              }
                              className="inline-flex items-center gap-1 rounded border border-obsidian-border px-1.5 py-0.5 text-[10px] font-bold text-obsidian-white/65 transition-colors hover:border-red-500/50 hover:text-danger disabled:opacity-40"
                            >
                              {cancelling === order.client_order_id ? (
                                <RefreshCw size={10} className="animate-spin" />
                              ) : (
                                <X size={10} />
                              )}
                              cancel
                            </button>
                          ) : (
                            <span className="text-obsidian-white/65">—</span>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            <div className="bento-card p-4">
              <h2 className="text-sm font-bold">Open positions</h2>
              {positions.length === 0 ? (
                <EmptyState
                  icon={<CheckCircle2 size={20} />}
                  title="Flat"
                  description="No position is exposed right now."
                />
              ) : (
                <div className="mt-3 space-y-2">
                  {positions.map((position) => (
                    <div
                      key={position.symbol}
                      className="rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 p-2.5"
                    >
                      <div className="flex items-center justify-between">
                        <span className="text-xs font-bold">{position.symbol}</span>
                        <span className="mono text-[11px] text-obsidian-white/65">
                          qty {position.quantity.toFixed(4)}
                        </span>
                      </div>
                      <dl className="mt-1.5 grid grid-cols-3 gap-2 text-[10px]">
                        <div>
                          <dt className="uppercase tracking-wider text-obsidian-white/65">Entry</dt>
                          <dd className="mono text-obsidian-white/75">{money(position.entry_price)}</dd>
                        </div>
                        <div>
                          <dt className="uppercase tracking-wider text-obsidian-white/65">Stop</dt>
                          <dd className="mono text-obsidian-cyan">{money(position.stop_price)}</dd>
                        </div>
                        <div>
                          <dt className="uppercase tracking-wider text-obsidian-white/65">Risk</dt>
                          <dd className="mono text-obsidian-white/75">{money(position.risk_quote)}</dd>
                        </div>
                      </dl>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="bento-card p-4">
              <h2 className="text-sm font-bold">Executed notional</h2>
              <p className="mt-0.5 text-[10px] text-obsidian-white/65">
                Largest filled orders in the tracked book
              </p>
              {barOrders.length === 0 ? (
                <EmptyState
                  icon={<Layers size={20} />}
                  title="Nothing executed yet"
                  description="Bars appear once an order has a non-zero cumulative quote quantity."
                />
              ) : (
                <div className="mt-3 space-y-2">
                  {barOrders.map((order) => {
                    const value = Number(order.cumulative_quote_quantity) || 0;
                    const width = summary.maxNotional > 0 ? (value / summary.maxNotional) * 100 : 0;
                    return (
                      <div key={order.client_order_id} className="text-[11px]">
                        <div className="mb-0.5 flex justify-between gap-2">
                          <span className="truncate text-obsidian-white/65">
                            <span
                              className={cn(
                                'font-bold',
                                isBuy(order) ? 'text-obsidian-cyan' : 'text-obsidian-copper',
                              )}
                            >
                              {order.side.toUpperCase()}
                            </span>{' '}
                            {order.symbol}
                          </span>
                          <span className="mono tabular-nums text-obsidian-white/70">
                            {quote(order.cumulative_quote_quantity)}
                          </span>
                        </div>
                        <div className="h-1.5 overflow-hidden rounded bg-obsidian-surface">
                          <div
                            className={cn(
                              'h-full transition-[width] duration-500',
                              isBuy(order) ? 'bg-obsidian-cyan' : 'bg-obsidian-copper',
                            )}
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
        </div>

        <div className="space-y-4 xl:col-span-4">
          <div className="bento-card p-4">
            <h2 className="text-sm font-bold">Controls</h2>
            <p className="mt-0.5 text-[10px] leading-relaxed text-obsidian-white/65">
              Writes the same PAUSE / STOP / KILL markers the CLI uses. Requires the command bearer
              token on the server.
            </p>
            <div className="mt-3 grid grid-cols-2 gap-2">
              {CONTROL_BUTTONS.map(({ command, label, Icon, danger, confirm }) => (
                <button
                  key={command}
                  type="button"
                  onClick={() => void run(command, confirm)}
                  disabled={pending !== null}
                  className={cn(
                    'flex items-center justify-center gap-1.5 rounded-md border px-2 py-2 text-xs font-bold transition-all active:scale-[0.98] disabled:opacity-40',
                    danger
                      ? 'border-red-500/40 text-danger hover:bg-red-500/10'
                      : 'border-obsidian-border text-obsidian-white/70 hover:border-obsidian-copper/60 hover:text-obsidian-copper',
                  )}
                >
                  {pending === command ? (
                    <RefreshCw size={12} className="animate-spin" />
                  ) : (
                    <Icon size={12} />
                  )}
                  {label}
                </button>
              ))}
            </div>
            <dl className="mt-3 space-y-1 border-t border-obsidian-border/60 pt-2 text-[10px]">
              {[
                ['paused', controls.paused],
                ['killed', controls.killed],
                ['stop_requested', controls.stop_requested],
              ].map(([label, active]) => (
                <div key={String(label)} className="flex items-center justify-between">
                  <dt className="font-mono text-obsidian-white/65">{label}</dt>
                  <dd
                    className={cn(
                      'mono font-bold',
                      active ? 'text-obsidian-copper' : 'text-obsidian-white/65',
                    )}
                  >
                    {active ? 'ACTIVE' : 'clear'}
                  </dd>
                </div>
              ))}
            </dl>
          </div>

          <div className="bento-card p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Manual market order</h2>
              <span
                className={cn(
                  'pill',
                  executionHosted
                    ? 'border-obsidian-cyan/40 text-obsidian-cyan'
                    : 'border-obsidian-border text-obsidian-white/65',
                )}
              >
                {executionHosted ? 'engine hosted' : 'monitoring only'}
              </span>
            </div>
            <p className="mt-1 text-[10px] leading-relaxed text-obsidian-white/65">
              Sends <code className="text-obsidian-white/65">POST /api/orders</code>. Without a hosted
              engine the server answers{' '}
              <code className="text-obsidian-white/65">503</code> and nothing is fabricated.
            </p>
            <form
              className="mt-3 space-y-2"
              onSubmit={(event) => {
                event.preventDefault();
                void submit();
              }}
            >
              <div className="grid grid-cols-2 gap-2">
                <label className="block">
                  <span className="mb-0.5 block text-[9px] uppercase tracking-wider text-obsidian-white/65">
                    Symbol
                  </span>
                  <select
                    value={symbol}
                    onChange={(event) => setSymbol(event.target.value)}
                    className="input !py-1.5 text-xs"
                  >
                    {['BTC/USDT', 'ETH/USDT', 'SOL/USDT'].map((item) => (
                      <option key={item} value={item}>
                        {item}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="block">
                  <span className="mb-0.5 block text-[9px] uppercase tracking-wider text-obsidian-white/65">
                    Quantity
                  </span>
                  <input
                    value={quantity}
                    onChange={(event) => setQuantity(event.target.value)}
                    inputMode="decimal"
                    placeholder="0.001"
                    className="input mono !py-1.5 text-xs"
                  />
                </label>
              </div>
              <div className="grid grid-cols-2 gap-2">
                {(['BUY', 'SELL'] as const).map((option) => (
                  <button
                    key={option}
                    type="button"
                    onClick={() => setSide(option)}
                    aria-pressed={side === option}
                    className={cn(
                      'rounded-md border py-1.5 text-xs font-bold transition-colors',
                      side === option
                        ? option === 'BUY'
                          ? 'border-obsidian-cyan/60 bg-obsidian-cyan/10 text-obsidian-cyan'
                          : 'border-obsidian-copper/60 bg-obsidian-copper/10 text-obsidian-copper'
                        : 'border-obsidian-border text-obsidian-white/65 hover:text-obsidian-white',
                    )}
                  >
                    {option}
                  </button>
                ))}
              </div>
              <button
                type="submit"
                disabled={submitting}
                className={cn(
                  'btn w-full justify-center',
                  side === 'BUY'
                    ? 'bg-obsidian-copper text-obsidian-black hover:shadow-glow-copper'
                    : 'border border-obsidian-cyan/50 text-obsidian-cyan hover:bg-obsidian-cyan/10',
                )}
              >
                {submitting ? (
                  <RefreshCw size={13} className="animate-spin" />
                ) : (
                  <Zap size={13} />
                )}
                Submit {side} market order
              </button>
            </form>
            <p className="mt-2 text-[10px] leading-relaxed text-obsidian-white/65">
              Only MARKET orders exist in this engine; a limit order is refused instead of being
              downgraded. Buys respect the pause and kill markers.
            </p>
          </div>

          {(discrepancies.length > 0 || untracked.length > 0) && (
            <div className="bento-card border-obsidian-copper/40 bg-obsidian-copper/5 p-4">
              <h2 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-obsidian-copper">
                <AlertTriangle size={12} /> Reconciliation
              </h2>
              <div className="mt-2 space-y-1.5 text-[11px]">
                {discrepancies.map((item) => (
                  <div
                    key={`${item.symbol}-${item.observed_at_ms}`}
                    className="rounded border border-obsidian-copper/25 px-2 py-1"
                  >
                    <div className="flex justify-between gap-2">
                      <span className="font-semibold">{item.symbol}</span>
                      <span className="text-obsidian-white/65">
                        {timeAgo(new Date(item.observed_at_ms).toISOString())}
                      </span>
                    </div>
                    <div className="mono text-[10px] text-obsidian-white/65">
                      local {item.local_quantity} · exchange {item.exchange_quantity}
                    </div>
                    <div className="text-[10px] text-obsidian-copper/90">{item.reason}</div>
                  </div>
                ))}
                {untracked.map((id) => (
                  <div key={id} className="mono truncate text-[10px] text-obsidian-white/65">
                    untracked order {id}
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="bento-card p-4">
            <h2 className="text-sm font-bold">Closed trades</h2>
            <p className="mt-0.5 text-[10px] text-obsidian-white/65">
              Newest first · from the persisted journal
            </p>
            {(closed.recent ?? []).length === 0 ? (
              <EmptyState
                icon={<CircleSlash size={20} />}
                title="No closed trades"
                description="A trade appears here when a position is closed by a stop or a signal exit."
              />
            ) : (
              <div className="mt-2 max-h-56 space-y-1 overflow-y-auto pr-1">
                {(closed.recent ?? []).map((trade) => (
                  <div
                    key={`${trade.symbol}-${trade.exit_time}-${trade.entry_time}`}
                    className="flex items-center justify-between gap-2 rounded border border-obsidian-border/40 px-2 py-1 text-[10px]"
                  >
                    <span className="font-semibold">{trade.symbol}</span>
                    <span className="text-obsidian-white/65">{trade.reason}</span>
                    <span
                      className={cn(
                        'mono font-bold',
                        trade.pnl >= 0 ? 'text-obsidian-cyan' : 'text-obsidian-copper',
                      )}
                    >
                      {signedMoney(trade.pnl)}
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
