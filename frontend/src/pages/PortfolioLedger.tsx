import { useMemo, useState } from 'react';
import { Link } from 'react-router-dom';
import {
  AlertTriangle,
  ArrowRight,
  CalendarClock,
  CircleSlash,
  Coins,
  Layers,
  ListChecks,
  RefreshCw,
  ShieldAlert,
  Wallet,
} from 'lucide-react';
import StatCard from '@/components/ui/StatCard';
import EmptyState from '@/components/ui/EmptyState';
import AnimatedNumber from '@/components/ui/AnimatedNumber';
import { PageSkeleton } from '@/components/ui/Skeleton';
import { useSnapshot } from '@/hooks/useSnapshot';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { money, signedMoney, shortId, timeAgo } from '@/lib/format';
import { cn } from '@/lib/cn';

type Tab = 'positions' | 'fills' | 'orders' | 'reconciliation';

const TABS: { id: Tab; label: string }[] = [
  { id: 'positions', label: 'Positions' },
  { id: 'fills', label: 'Fills' },
  { id: 'orders', label: 'Orders' },
  { id: 'reconciliation', label: 'Reconciliation' },
];

export default function PortfolioLedger() {
  useDocumentTitle('Portfolio');
  const { snapshot, loading, error } = useSnapshot();
  const [tab, setTab] = useState<Tab>('positions');

  const positions = snapshot?.positions ?? [];
  const closed = snapshot?.closed_trades ?? { count: 0, realized_pnl: 0, wins: 0, losses: 0, recent: [] };
  const risk = snapshot?.risk ?? { day: null, day_start_equity: null, paused_day: null };
  const orders = useMemo(() => snapshot?.exchange.orders ?? [], [snapshot]);
  const discrepancies = snapshot?.exchange.discrepancies ?? [];
  const untracked = snapshot?.exchange.untracked_open_orders ?? [];
  const halted = snapshot?.halted ?? false;

  const fills = useMemo(
    () =>
      orders
        .filter((order) => Number(order.executed_quantity) > 0)
        .sort(
          (left, right) =>
            Number(right.cumulative_quote_quantity) - Number(left.cumulative_quote_quantity),
        ),
    [orders],
  );

  const openRisk = positions.reduce((sum, position) => sum + position.risk_quote, 0);
  const equity = risk.day_start_equity;
  const equityAfterPnl = equity == null ? null : equity + closed.realized_pnl;

  if (loading && !snapshot) {
    return <PageSkeleton />;
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold tracking-tight sm:text-2xl">Portfolio & ledger</h1>
          <p className="mt-0.5 text-xs text-obsidian-white/45">
            Persisted positions, executed quantity and the reconciliation state behind them.
          </p>
        </div>
        {halted && (
          <span className="pill border-red-500/50 bg-red-500/10 text-red-400">
            <ShieldAlert size={11} /> engine halted
          </span>
        )}
      </div>

      {error && (
        <div className="rounded-md border border-red-500/40 bg-red-500/10 px-3 py-2 text-[11px] text-red-300">
          Snapshot unavailable: {error}
        </div>
      )}

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard
          label="Day-start equity"
          value={equity == null ? '—' : money(equity)}
          hint={
            equity == null
              ? 'not recorded for this day yet'
              : equityAfterPnl == null
                ? 'realized PnL pending'
                : `after realized ${signedMoney(closed.realized_pnl)}`
          }
          icon={<Coins size={15} />}
        />
        <StatCard
          label="Open risk"
          value={<AnimatedNumber value={openRisk} prefix="$" />}
          hint={`${positions.length} open position${positions.length === 1 ? '' : 's'}`}
          icon={<Layers size={15} />}
          tone={positions.length > 0 ? 'copper' : 'default'}
        />
        <StatCard
          label="Executed notional"
          value={
            <AnimatedNumber
              value={fills.reduce((sum, order) => sum + Number(order.cumulative_quote_quantity || 0), 0)}
              prefix="$"
            />
          }
          hint={`${fills.length} order${fills.length === 1 ? '' : 's'} with fills`}
          icon={<Wallet size={15} />}
        />
        <StatCard
          label="Reconciliation"
          value={discrepancies.length === 0 ? 'clean' : `${discrepancies.length} issue(s)`}
          hint={
            untracked.length === 0
              ? 'nothing untracked on the exchange'
              : `${untracked.length} untracked open order(s)`
          }
          icon={<ListChecks size={15} />}
          tone={discrepancies.length > 0 ? 'danger' : 'cyan'}
        />
      </div>

      {(discrepancies.length > 0 || untracked.length > 0) && (
        <div className="flex flex-wrap items-start gap-2 rounded-md border border-obsidian-copper/40 bg-obsidian-copper/10 px-3 py-2 text-[11px] text-obsidian-copper">
          <AlertTriangle size={13} className="mt-0.5 shrink-0" />
          <span className="flex-1">
            Local state and exchange state disagree. The engine refuses to resume until
            reconciliation is clean — resolve it before restarting the loop.
          </span>
          <button
            type="button"
            onClick={() => setTab('reconciliation')}
            className="flex items-center gap-1 font-semibold hover:underline"
          >
            Inspect <ArrowRight size={11} />
          </button>
        </div>
      )}

      <div className="bento-card p-0">
        <div className="flex flex-wrap items-center gap-1 border-b border-obsidian-border/70 px-2">
          {TABS.map((item) => {
            const count =
              item.id === 'positions'
                ? positions.length
                : item.id === 'fills'
                  ? fills.length
                  : item.id === 'orders'
                    ? orders.length
                    : discrepancies.length + untracked.length;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id)}
                aria-pressed={tab === item.id}
                className={cn(
                  'relative px-3 py-2.5 text-[11px] font-bold uppercase tracking-wider transition-colors',
                  tab === item.id
                    ? 'text-obsidian-copper'
                    : 'text-obsidian-white/40 hover:text-obsidian-white/75',
                )}
              >
                {item.label}
                <span className="ml-1.5 rounded-full border border-obsidian-border px-1.5 py-0.5 text-[9px] text-obsidian-white/40">
                  {count}
                </span>
                {tab === item.id && (
                  <span className="absolute inset-x-2 -bottom-px h-0.5 rounded-full bg-obsidian-copper" />
                )}
              </button>
            );
          })}
          <span className="ml-auto hidden items-center gap-1 pr-2 text-[10px] text-obsidian-white/30 sm:flex">
            <CalendarClock size={11} /> updated{' '}
            {timeAgo(snapshot?.generated_at)}
          </span>
        </div>

        <div className="p-4">
          {tab === 'positions' &&
            (positions.length === 0 ? (
              <EmptyState
                icon={<Wallet size={20} />}
                title="No open positions"
                description="Nothing is at risk right now. Positions appear here as soon as the engine fills an entry."
                action={
                  <Link to="/terminal" className="btn-secondary">
                    Open terminal <ArrowRight size={12} />
                  </Link>
                }
              />
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full min-w-[760px] text-left text-xs">
                  <thead>
                    <tr className="border-b border-obsidian-border/60 text-[10px] uppercase tracking-wider text-obsidian-white/35">
                      <th className="pb-1.5 pr-3 font-semibold">Symbol</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Quantity</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Entry</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Stop</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">ATR</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Risk</th>
                      <th className="pb-1.5 pr-3 font-semibold">Entry id</th>
                      <th className="pb-1.5 text-right font-semibold">Opened</th>
                    </tr>
                  </thead>
                  <tbody className="font-mono">
                    {positions.map((position) => (
                      <tr
                        key={position.client_order_id || position.symbol}
                        className="border-b border-obsidian-border/20 transition-colors hover:bg-obsidian-border/20"
                      >
                        <td className="py-2 pr-3 font-sans font-semibold">{position.symbol}</td>
                        <td className="py-2 pr-3 text-right">{position.quantity.toFixed(6)}</td>
                        <td className="py-2 pr-3 text-right">{money(position.entry_price)}</td>
                        <td className="py-2 pr-3 text-right text-obsidian-cyan">
                          {money(position.stop_price)}
                        </td>
                        <td className="py-2 pr-3 text-right text-obsidian-white/55">
                          {position.atr.toFixed(4)}
                        </td>
                        <td className="py-2 pr-3 text-right text-obsidian-copper">
                          {money(position.risk_quote)}
                        </td>
                        <td
                          className="py-2 pr-3 text-obsidian-white/45"
                          title={position.client_order_id}
                        >
                          {shortId(position.client_order_id, 12)}
                        </td>
                        <td className="py-2 text-right text-obsidian-white/45">
                          {timeAgo(position.entry_time)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))}

          {tab === 'fills' &&
            (fills.length === 0 ? (
              <EmptyState
                icon={<CircleSlash size={20} />}
                title="No fills recorded"
                description="A row appears once an order reports a non-zero executed quantity."
              />
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full min-w-[720px] text-left text-xs">
                  <thead>
                    <tr className="border-b border-obsidian-border/60 text-[10px] uppercase tracking-wider text-obsidian-white/35">
                      <th className="pb-1.5 pr-3 font-semibold">Client id</th>
                      <th className="pb-1.5 pr-3 font-semibold">Symbol</th>
                      <th className="pb-1.5 pr-3 font-semibold">Side</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Executed</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Quote</th>
                      <th className="pb-1.5 pr-3 font-semibold">Status</th>
                      <th className="pb-1.5 text-right font-semibold">Signal candle</th>
                    </tr>
                  </thead>
                  <tbody className="font-mono">
                    {fills.map((order) => (
                      <tr
                        key={order.client_order_id}
                        className="border-b border-obsidian-border/20 transition-colors hover:bg-obsidian-border/20"
                      >
                        <td className="py-2 pr-3 text-obsidian-white/55">
                          {shortId(order.client_order_id, 14)}
                        </td>
                        <td className="py-2 pr-3 font-sans font-semibold">{order.symbol}</td>
                        <td
                          className={cn(
                            'py-2 pr-3 font-bold',
                            order.side.toUpperCase() === 'BUY'
                              ? 'text-obsidian-cyan'
                              : 'text-obsidian-copper',
                          )}
                        >
                          {order.side.toUpperCase()}
                        </td>
                        <td className="py-2 pr-3 text-right">{order.executed_quantity}</td>
                        <td className="py-2 pr-3 text-right">
                          {money(Number(order.cumulative_quote_quantity) || 0)}
                        </td>
                        <td className="py-2 pr-3 font-sans text-obsidian-white/55">
                          {order.status.replace(/_/g, ' ')}
                        </td>
                        <td className="py-2 text-right text-obsidian-white/40">
                          {order.signal_candle ?? '—'}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))}

          {tab === 'orders' &&
            (orders.length === 0 ? (
              <EmptyState
                icon={<CircleSlash size={20} />}
                title="No tracked orders"
                description="The engine persists every order it prepares, including rejected ones."
              />
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full min-w-[760px] text-left text-xs">
                  <thead>
                    <tr className="border-b border-obsidian-border/60 text-[10px] uppercase tracking-wider text-obsidian-white/35">
                      <th className="pb-1.5 pr-3 font-semibold">Client id</th>
                      <th className="pb-1.5 pr-3 font-semibold">Symbol</th>
                      <th className="pb-1.5 pr-3 font-semibold">Side</th>
                      <th className="pb-1.5 pr-3 font-semibold">Status</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Requested</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Executed</th>
                      <th className="pb-1.5 font-semibold">Reason</th>
                    </tr>
                  </thead>
                  <tbody className="font-mono">
                    {orders.map((order) => (
                      <tr
                        key={order.client_order_id}
                        className="border-b border-obsidian-border/20 transition-colors hover:bg-obsidian-border/20"
                      >
                        <td className="py-2 pr-3 text-obsidian-white/55">
                          {shortId(order.client_order_id, 14)}
                        </td>
                        <td className="py-2 pr-3 font-sans font-semibold">{order.symbol}</td>
                        <td className="py-2 pr-3">{order.side.toUpperCase()}</td>
                        <td className="py-2 pr-3 font-sans">{order.status.replace(/_/g, ' ')}</td>
                        <td className="py-2 pr-3 text-right">{order.requested_quantity}</td>
                        <td className="py-2 pr-3 text-right">{order.executed_quantity}</td>
                        <td className="py-2 font-sans text-obsidian-white/45">
                          {order.discrepancy ?? order.reason ?? '—'}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))}

          {tab === 'reconciliation' &&
            (discrepancies.length === 0 && untracked.length === 0 ? (
              <EmptyState
                icon={<ListChecks size={20} />}
                title="No discrepancies"
                description="Local persisted quantities agree with the exchange on the last check."
              />
            ) : (
              <div className="space-y-3">
                {discrepancies.map((item) => (
                  <div
                    key={`${item.symbol}-${item.observed_at_ms}`}
                    className="rounded-md border border-obsidian-copper/40 bg-obsidian-copper/5 p-3"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-xs font-bold">{item.symbol}</span>
                      <span className="mono text-[10px] text-obsidian-white/40">
                        observed {timeAgo(new Date(item.observed_at_ms).toISOString())}
                      </span>
                    </div>
                    <div className="mono mt-1 grid grid-cols-2 gap-2 text-[11px] text-obsidian-white/60">
                      <span>local {item.local_quantity}</span>
                      <span>exchange {item.exchange_quantity}</span>
                    </div>
                    <p className="mt-1 text-[11px] text-obsidian-copper/90">{item.reason}</p>
                  </div>
                ))}
                {untracked.length > 0 && (
                  <div className="rounded-md border border-obsidian-border/60 p-3">
                    <div className="text-xs font-bold">Untracked open orders</div>
                    <ul className="mono mt-1 space-y-0.5 text-[11px] text-obsidian-white/55">
                      {untracked.map((id) => (
                        <li key={id} className="truncate">
                          {id}
                        </li>
                      ))}
                    </ul>
                    <p className="mt-1 text-[10px] text-obsidian-white/35">
                      These exist on the exchange but not in local state. Cancel or adopt them before
                      resuming.
                    </p>
                  </div>
                )}
              </div>
            ))}
        </div>
      </div>

      <div className="bento-card p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-sm font-bold">Closed trades</h2>
          <span className="text-[10px] text-obsidian-white/35">
            {closed.count} total · realized {signedMoney(closed.realized_pnl)}
          </span>
        </div>
        {(closed.recent ?? []).length === 0 ? (
          <EmptyState
            icon={<RefreshCw size={20} />}
            title="No closed trades yet"
            description="Realized outcomes are appended to the journal when a position closes."
          />
        ) : (
          <div className="mt-2 overflow-x-auto">
            <table className="w-full min-w-[680px] text-left text-xs">
              <thead>
                <tr className="border-b border-obsidian-border/60 text-[10px] uppercase tracking-wider text-obsidian-white/35">
                  <th className="pb-1.5 pr-3 font-semibold">Symbol</th>
                  <th className="pb-1.5 pr-3 text-right font-semibold">Entry</th>
                  <th className="pb-1.5 pr-3 text-right font-semibold">Exit</th>
                  <th className="pb-1.5 pr-3 text-right font-semibold">Qty</th>
                  <th className="pb-1.5 pr-3 font-semibold">Reason</th>
                  <th className="pb-1.5 pr-3 text-right font-semibold">PnL</th>
                  <th className="pb-1.5 text-right font-semibold">Closed</th>
                </tr>
              </thead>
              <tbody className="font-mono">
                {(closed.recent ?? []).map((trade) => (
                  <tr
                    key={`${trade.symbol}-${trade.entry_time}-${trade.exit_time}`}
                    className="border-b border-obsidian-border/20"
                  >
                    <td className="py-2 pr-3 font-sans font-semibold">{trade.symbol}</td>
                    <td className="py-2 pr-3 text-right">{money(trade.entry)}</td>
                    <td className="py-2 pr-3 text-right">{money(trade.exit)}</td>
                    <td className="py-2 pr-3 text-right">{trade.qty.toFixed(4)}</td>
                    <td className="py-2 pr-3 font-sans text-obsidian-white/55">{trade.reason}</td>
                    <td
                      className={cn(
                        'py-2 pr-3 text-right font-bold',
                        trade.pnl >= 0 ? 'text-obsidian-cyan' : 'text-obsidian-copper',
                      )}
                    >
                      {signedMoney(trade.pnl)}
                    </td>
                    <td className="py-2 text-right text-obsidian-white/40">
                      {timeAgo(trade.exit_time)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <p className="mt-2 text-[10px] leading-relaxed text-obsidian-white/30">
          There is no available-margin figure because this engine does not track a margin account: it
          trades spot with a fixed day-start equity and a per-trade risk budget.
        </p>
      </div>
    </div>
  );
}
