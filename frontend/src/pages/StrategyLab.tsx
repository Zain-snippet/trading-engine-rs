import { useMemo } from 'react';
import {
  ArrowDownRight,
  ArrowUpRight,
  BarChart3,
  CircleSlash,
  FlaskConical,
  Percent,
  Scale,
  Target,
  TrendingUp,
} from 'lucide-react';
import StatCard from '@/components/ui/StatCard';
import Donut from '@/components/ui/Donut';
import EmptyState from '@/components/ui/EmptyState';
import AnimatedNumber from '@/components/ui/AnimatedNumber';
import { PageSkeleton } from '@/components/ui/Skeleton';
import { useSnapshot } from '@/hooks/useSnapshot';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { money, signedMoney, timeAgo } from '@/lib/format';
import { cn } from '@/lib/cn';
import type { ClosedTrade } from '@/types';

/** Cumulative realized PnL across the journal's newest-first slice. */
function buildSeries(trades: ClosedTrade[]): { pnl: number; cumulative: number }[] {
  const chronological = [...trades].reverse();
  let running = 0;
  return chronological.map((trade) => {
    running += trade.pnl;
    return { pnl: trade.pnl, cumulative: running };
  });
}

function EquityCurve({ trades }: { trades: ClosedTrade[] }) {
  const series = buildSeries(trades);
  const width = 640;
  const height = 200;
  const padding = 8;

  const values = series.map((point) => point.cumulative);
  const min = Math.min(0, ...values);
  const max = Math.max(0, ...values);
  const span = max - min || 1;
  const x = (index: number) =>
    padding + (series.length === 1 ? (width - padding * 2) / 2 : (index / (series.length - 1)) * (width - padding * 2));
  const y = (value: number) => height - padding - ((value - min) / span) * (height - padding * 2);
  const zeroY = y(0);

  const line = series
    .map((point, index) => `${index === 0 ? 'M' : 'L'}${x(index).toFixed(1)},${y(point.cumulative).toFixed(1)}`)
    .join(' ');
  const area = `${line} L${x(series.length - 1).toFixed(1)},${zeroY.toFixed(1)} L${x(0).toFixed(1)},${zeroY.toFixed(1)} Z`;
  const last = values[values.length - 1] ?? 0;
  const rising = last >= 0;

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className="h-full w-full"
      role="img"
      aria-label={`Cumulative realized PnL across ${series.length} closed trades, ending at ${last.toFixed(2)} USDT`}
    >
      <defs>
        <linearGradient id="equity-fill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={rising ? '#06B6D4' : '#F59E0B'} stopOpacity="0.25" />
          <stop offset="100%" stopColor={rising ? '#06B6D4' : '#F59E0B'} stopOpacity="0" />
        </linearGradient>
      </defs>
      <line
        x1={padding}
        x2={width - padding}
        y1={zeroY}
        y2={zeroY}
        stroke="currentColor"
        className="text-obsidian-border"
        strokeDasharray="3 4"
        strokeWidth="1"
      />
      <path d={area} fill="url(#equity-fill)" />
      <path
        d={line}
        fill="none"
        stroke={rising ? '#06B6D4' : '#F59E0B'}
        strokeWidth="1.75"
        strokeLinejoin="round"
        strokeLinecap="round"
      />
      {series.length > 0 && (
        <circle
          cx={x(series.length - 1)}
          cy={y(last)}
          r="3"
          fill={rising ? '#06B6D4' : '#F59E0B'}
          className="animate-fade-in"
        />
      )}
    </svg>
  );
}

export default function StrategyLab() {
  useDocumentTitle('Strategy Lab');
  const { snapshot, loading, error } = useSnapshot();

  const closed = snapshot?.closed_trades ?? {
    count: 0,
    realized_pnl: 0,
    wins: 0,
    losses: 0,
    recent: [],
  };
  const trades = useMemo(() => closed.recent ?? [], [closed.recent]);
  const positions = snapshot?.positions ?? [];

  const stats = useMemo(() => {
    const wins = trades.filter((trade) => trade.pnl > 0);
    const losses = trades.filter((trade) => trade.pnl <= 0);
    const grossWin = wins.reduce((sum, trade) => sum + trade.pnl, 0);
    const grossLoss = Math.abs(losses.reduce((sum, trade) => sum + trade.pnl, 0));
    const avgWin = wins.length > 0 ? grossWin / wins.length : null;
    const avgLoss = losses.length > 0 ? grossLoss / losses.length : null;
    const winRate = trades.length > 0 ? (wins.length / trades.length) * 100 : null;
    const profitFactor = grossLoss > 0 ? grossWin / grossLoss : null;
    // Expectancy per trade in quote currency, using the observed sample.
    const expectancy = trades.length > 0 ? (grossWin - grossLoss) / trades.length : null;
    const withR = trades.filter((trade) => trade.r != null);
    const avgR = withR.length > 0 ? withR.reduce((sum, trade) => sum + (trade.r ?? 0), 0) / withR.length : null;
    const reasons = trades.reduce<Record<string, number>>((acc, trade) => {
      acc[trade.reason] = (acc[trade.reason] ?? 0) + 1;
      return acc;
    }, {});
    return { wins, losses, avgWin, avgLoss, winRate, profitFactor, expectancy, avgR, reasons };
  }, [trades]);

  if (loading && !snapshot) {
    return <PageSkeleton />;
  }

  const sampleNote =
    trades.length > 0 && trades.length < closed.count
      ? `Showing the newest ${trades.length} of ${closed.count} closed trades.`
      : null;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold tracking-tight sm:text-2xl">Strategy lab</h1>
          <p className="mt-0.5 text-xs text-obsidian-white/45">
            Outcome statistics computed from the persisted closed-trade journal. Nothing here is
            simulated or back-filled.
          </p>
        </div>
        <span className="pill border-obsidian-border text-obsidian-white/45">
          <FlaskConical size={11} /> live journal
        </span>
      </div>

      {error && (
        <div className="rounded-md border border-red-500/40 bg-red-500/10 px-3 py-2 text-[11px] text-red-300">
          Snapshot unavailable: {error}
        </div>
      )}

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard
          label="Closed trades"
          value={closed.count}
          hint={`${positions.length} still open`}
          icon={<BarChart3 size={15} />}
        />
        <StatCard
          label="Win rate"
          value={stats.winRate == null ? '—' : `${stats.winRate.toFixed(1)}%`}
          hint={
            stats.winRate == null
              ? 'no closed trades yet'
              : `${stats.wins.length} wins · ${stats.losses.length} losses`
          }
          icon={<Percent size={15} />}
          tone="cyan"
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
          hint={
            stats.expectancy == null ? 'expectancy —' : `expectancy ${signedMoney(stats.expectancy)}/trade`
          }
          icon={<TrendingUp size={15} />}
        />
        <StatCard
          label="Profit factor"
          value={stats.profitFactor == null ? '—' : stats.profitFactor.toFixed(2)}
          hint={stats.profitFactor == null ? 'needs at least one loss' : 'gross win ÷ gross loss'}
          icon={<Scale size={15} />}
          tone={stats.profitFactor != null && stats.profitFactor < 1 ? 'danger' : 'default'}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div className="space-y-4 xl:col-span-8">
          <div className="bento-card flex h-[22rem] flex-col p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Cumulative realized PnL</h2>
              <span className="text-[10px] text-obsidian-white/35">
                {trades.length > 0 ? `${trades.length} trades` : 'no trades'}
              </span>
            </div>
            {trades.length === 0 ? (
              <EmptyState
                icon={<CircleSlash size={20} />}
                title="No closed trades to plot"
                description="The curve is derived from realized outcomes, so it stays empty until the engine closes its first position."
              />
            ) : (
              <div className="mt-2 flex-1">
                <EquityCurve trades={trades} />
              </div>
            )}
          </div>

          <div className="bento-card p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Trade history</h2>
              {sampleNote && <span className="text-[10px] text-obsidian-white/35">{sampleNote}</span>}
            </div>
            {trades.length === 0 ? (
              <EmptyState
                icon={<Target size={20} />}
                title="No trades recorded"
                description="Entries appear here with entry, exit, size, R multiple and the exit reason."
              />
            ) : (
              <div className="mt-3 overflow-x-auto">
                <table className="w-full min-w-[640px] text-left text-xs">
                  <thead>
                    <tr className="border-b border-obsidian-border/60 text-[10px] uppercase tracking-wider text-obsidian-white/35">
                      <th className="pb-1.5 pr-3 font-semibold">Symbol</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Entry</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Exit</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Qty</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">R</th>
                      <th className="pb-1.5 pr-3 font-semibold">Reason</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">PnL</th>
                      <th className="pb-1.5 text-right font-semibold">Closed</th>
                    </tr>
                  </thead>
                  <tbody className="font-mono">
                    {trades.map((trade) => (
                      <tr
                        key={`${trade.symbol}-${trade.entry_time}-${trade.exit_time}`}
                        className="border-b border-obsidian-border/20 transition-colors hover:bg-obsidian-border/20"
                      >
                        <td className="py-2 pr-3 font-sans font-semibold">{trade.symbol}</td>
                        <td className="py-2 pr-3 text-right">{money(trade.entry)}</td>
                        <td className="py-2 pr-3 text-right">{money(trade.exit)}</td>
                        <td className="py-2 pr-3 text-right">{trade.qty.toFixed(4)}</td>
                        <td className="py-2 pr-3 text-right">
                          {trade.r == null ? '—' : trade.r.toFixed(2)}
                        </td>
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
          </div>
        </div>

        <div className="space-y-4 xl:col-span-4">
          <div className="bento-card p-4">
            <h2 className="text-sm font-bold">Distribution</h2>
            <div className="mt-3 flex items-center gap-4">
              <Donut wins={stats.wins.length} losses={stats.losses.length} size={124} />
              <div className="flex-1 space-y-2 text-[11px]">
                <div className="flex items-center gap-2">
                  <ArrowUpRight size={12} className="text-obsidian-cyan" />
                  <span className="text-obsidian-white/50">Avg win</span>
                  <span className="mono ml-auto font-semibold">
                    {stats.avgWin == null ? '—' : money(stats.avgWin)}
                  </span>
                </div>
                <div className="flex items-center gap-2">
                  <ArrowDownRight size={12} className="text-obsidian-copper" />
                  <span className="text-obsidian-white/50">Avg loss</span>
                  <span className="mono ml-auto font-semibold">
                    {stats.avgLoss == null ? '—' : money(stats.avgLoss)}
                  </span>
                </div>
                <div className="flex items-center gap-2 border-t border-obsidian-border/50 pt-2">
                  <Scale size={12} className="text-obsidian-white/35" />
                  <span className="text-obsidian-white/50">Avg R</span>
                  <span className="mono ml-auto font-semibold">
                    {stats.avgR == null ? '—' : stats.avgR.toFixed(2)}
                  </span>
                </div>
              </div>
            </div>
          </div>

          <div className="bento-card p-4">
            <h2 className="text-sm font-bold">Exit reasons</h2>
            {Object.keys(stats.reasons).length === 0 ? (
              <p className="mt-2 text-[11px] text-obsidian-white/35">
                No exits recorded yet.
              </p>
            ) : (
              <div className="mt-2 space-y-1.5">
                {Object.entries(stats.reasons)
                  .sort((left, right) => right[1] - left[1])
                  .map(([reason, count]) => {
                    const share = trades.length > 0 ? (count / trades.length) * 100 : 0;
                    return (
                      <div key={reason}>
                        <div className="flex justify-between text-[10px]">
                          <span className="text-obsidian-white/60">{reason}</span>
                          <span className="mono text-obsidian-white/45">{count}</span>
                        </div>
                        <div className="mt-0.5 h-1 overflow-hidden rounded bg-obsidian-surface">
                          <div
                            className="h-full rounded bg-obsidian-copper/70 transition-[width] duration-500"
                            style={{ width: `${share}%` }}
                          />
                        </div>
                      </div>
                    );
                  })}
              </div>
            )}
          </div>

          <div className="bento-card p-4">
            <h2 className="text-sm font-bold">Sizing rules</h2>
            <p className="mt-1 text-[10px] leading-relaxed text-obsidian-white/40">
              Read from the config the server loaded, not from this page: each position stores the ATR
              it was sized with, so the numbers are checkable.
            </p>
            <ul className="mt-2 space-y-1 text-[10px] leading-relaxed text-obsidian-white/55">
              <li>· Entry on a channel breakout (`entry_n` bars), exit on the shorter channel.</li>
              <li>· Stop at `stop_mult × ATR`, so risk per unit is known before entry.</li>
              <li>· Quantity sized so that risk ≈ `risk_per_trade` of equity.</li>
              <li>· New entries stop for the day at `daily_loss_cap`.</li>
            </ul>
            <p className="mono mt-2 truncate text-[10px] text-obsidian-white/30" title={snapshot?.config_path}>
              {snapshot?.config_path ?? 'config path unavailable'}
            </p>
          </div>

          <div className="bento-card p-4">
            <h2 className="text-sm font-bold">Not computed</h2>
            <ul className="mt-2 space-y-1 text-[10px] leading-relaxed text-obsidian-white/40">
              <li>· Sharpe and Sortino — the engine does not track a returns series.</li>
              <li>· Backtests — this page reflects executed trades only.</li>
              <li>· Maximum drawdown — needs an equity series, not realized PnL alone.</li>
            </ul>
            <p className="mt-2 border-t border-obsidian-border/50 pt-2 text-[10px] leading-relaxed text-obsidian-white/30">
              Statistics over fewer than ~20 trades are not meaningful. Treat early numbers as
              bookkeeping, not evidence of edge.
            </p>
          </div>
        </div>
      </div>
    </div>
  );
}
