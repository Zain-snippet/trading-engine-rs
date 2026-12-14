import { useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import {
  Activity,
  ArrowRight,
  CheckCircle2,
  CircleSlash,
  Gauge,
  Layers,
  Pause,
  Play,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  TrendingUp,
  Wallet,
} from 'lucide-react';
import StatCard from '@/components/ui/StatCard';
import Donut from '@/components/ui/Donut';
import AnimatedNumber from '@/components/ui/AnimatedNumber';
import EmptyState from '@/components/ui/EmptyState';
import StatusDot from '@/components/ui/StatusDot';
import { labelColor, toneForLifecycle } from '@/components/ui/status';
import { PageSkeleton } from '@/components/ui/Skeleton';
import { useSnapshot } from '@/hooks/useSnapshot';
import { useHealth } from '@/hooks/useHealth';
import { useStreamStatus } from '@/hooks/useStreamStatus';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { useAuth } from '@/context/auth';
import { usePreferences } from '@/context/preferences';
import { useToast } from '@/context/toast';
import { sendControl, type ControlCommand } from '@/lib/apiClient';
import { money, signedMoney, shortId, timeAgo, clock } from '@/lib/format';
import { cn } from '@/lib/cn';

const WORKING = ['prepared', 'submitting', 'unknown', 'new', 'partially_filled'];

function statusPill(status: string): string {
  if (status === 'filled') return 'border-obsidian-cyan/40 bg-obsidian-cyan/10 text-obsidian-cyan';
  if (WORKING.includes(status)) return 'border-obsidian-copper/40 bg-obsidian-copper/10 text-obsidian-copper';
  if (status === 'rejected') return 'border-red-500/40 bg-red-500/10 text-red-400';
  return 'border-obsidian-border bg-obsidian-surface/60 text-obsidian-white/60';
}

export default function Dashboard() {
  useDocumentTitle('Dashboard');
  const navigate = useNavigate();
  const { snapshot, loading, error } = useSnapshot();
  const { health } = useHealth();
  const { status: streamStatus, updatedAt } = useStreamStatus();
  const { user, authRequired } = useAuth();
  const { settings } = usePreferences();
  const { toast } = useToast();
  const [pending, setPending] = useState<ControlCommand | null>(null);

  if (loading && !snapshot) {
    return <PageSkeleton />;
  }

  const controls = snapshot?.controls ?? { paused: false, killed: false, stop_requested: false };
  const positions = snapshot?.positions ?? [];
  const orders = snapshot?.exchange.orders ?? [];
  const discrepancies = snapshot?.exchange.discrepancies ?? [];
  const closed = snapshot?.closed_trades ?? { count: 0, realized_pnl: 0, wins: 0, losses: 0 };
  const lifecycle = snapshot?.server?.lifecycle ?? 'unknown';
  const protectiveMode = snapshot?.server?.protective_mode ?? 'Unknown';
  const tone = toneForLifecycle(lifecycle);
  const openRisk = positions.reduce((sum, position) => sum + position.risk_quote, 0);
  const working = orders.filter((order) => WORKING.includes(order.status)).length;
  const executionHosted = health?.execution_hosted ?? false;

  const displayName =
    settings.display_name?.trim() ||
    user?.name?.trim() ||
    user?.email?.split('@')[0] ||
    'Operator';

  const run = async (command: ControlCommand) => {
    setPending(command);
    const result = await sendControl(command);
    setPending(null);
    if (result.ok) {
      toast({ tone: 'success', title: `${command} accepted`, description: 'Engine control marker updated.' });
    } else {
      toast({
        tone: 'error',
        title: `${command} refused`,
        description: result.message ?? 'the server rejected the command',
      });
    }
  };

  const alerts = [
    ...(snapshot?.halted
      ? [{ tone: 'danger' as const, text: 'Engine is halted. Resume requires resolved reconciliation.' }]
      : []),
    ...(protectiveMode === 'ProcessPolledUnattendedUnsafe'
      ? [{ tone: 'danger' as const, text: 'Open positions are process-polled with no engine running.' }]
      : []),
    ...(discrepancies.length > 0
      ? [{ tone: 'warning' as const, text: `${discrepancies.length} reconciliation discrepancy(ies) awaiting review.` }]
      : []),
    ...(snapshot?.exchange.untracked_open_orders?.length
      ? [
          {
            tone: 'warning' as const,
            text: `${snapshot.exchange.untracked_open_orders.length} untracked open order(s) on the exchange.`,
          },
        ]
      : []),
    ...(error ? [{ tone: 'danger' as const, text: `Snapshot unavailable: ${error}` }] : []),
  ];

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold tracking-tight sm:text-2xl">
            {greeting()}, {displayName}
          </h1>
          <p className="mt-0.5 text-xs text-obsidian-white/45">
            {executionHosted
              ? 'A live engine is hosted by this server; order routes execute real testnet orders.'
              : 'Monitoring-only server: order routes answer 503 instead of fabricating fills.'}
          </p>
        </div>
        <div className="flex items-center gap-2 text-[10px] text-obsidian-white/40">
          <StatusDot tone={streamStatus === 'offline' ? 'danger' : 'ok'} pulse />
          <span>
            {streamStatus} · snapshot {timeAgo(updatedAt ? new Date(updatedAt).toISOString() : null)}
          </span>
          {snapshot?.generated_at && (
            <span className="hidden sm:inline">· engine clock {clock(snapshot.generated_at)}</span>
          )}
        </div>
      </div>

      {alerts.length > 0 && (
        <div className="space-y-1.5">
          {alerts.map((alert) => (
            <div
              key={alert.text}
              className={cn(
                'flex items-start gap-2 rounded-md border px-3 py-2 text-[11px]',
                alert.tone === 'danger'
                  ? 'border-red-500/40 bg-red-500/10 text-red-300'
                  : 'border-obsidian-copper/40 bg-obsidian-copper/10 text-obsidian-copper',
              )}
              role="status"
            >
              <ShieldAlert size={13} className="mt-0.5 shrink-0" />
              <span>{alert.text}</span>
            </div>
          ))}
        </div>
      )}

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard
          label="Lifecycle"
          value={
            <span className={cn('flex items-center gap-2', labelColor(tone))}>
              <StatusDot tone={tone} pulse={lifecycle === 'running'} />
              {lifecycle}
            </span>
          }
          hint={controls.paused ? 'paused by operator' : controls.killed ? 'kill switch active' : 'no operator hold'}
          icon={<Activity size={15} />}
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
          icon={<TrendingUp size={15} />}
        />
        <StatCard
          label="Open risk"
          value={<AnimatedNumber value={openRisk} prefix="$" />}
          hint={`${positions.length} open position${positions.length === 1 ? '' : 's'}`}
          icon={<Layers size={15} />}
        />
        <StatCard
          label="Working orders"
          value={working}
          hint={`${orders.length} tracked · ${discrepancies.length} discrepancies`}
          icon={<Gauge size={15} />}
          tone={working > 0 ? 'copper' : 'default'}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div className="xl:col-span-4">
          <div className="bento-card h-full p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Win / loss distribution</h2>
              <span className="pill border-obsidian-border text-obsidian-white/45">closed</span>
            </div>
            <div className="mt-4 flex items-center gap-5">
              <Donut wins={closed.wins} losses={closed.losses} />
              <div className="space-y-2 text-xs">
                <div className="flex items-center gap-2">
                  <span className="h-2 w-2 rounded-full bg-obsidian-cyan" />
                  <span className="text-obsidian-white/60">Wins</span>
                  <span className="mono ml-auto font-semibold">{closed.wins}</span>
                </div>
                <div className="flex items-center gap-2">
                  <span className="h-2 w-2 rounded-full bg-obsidian-copper" />
                  <span className="text-obsidian-white/60">Losses</span>
                  <span className="mono ml-auto font-semibold">{closed.losses}</span>
                </div>
                <div className="flex items-center gap-2 border-t border-obsidian-border/60 pt-2">
                  <span className="text-obsidian-white/60">Realized</span>
                  <span
                    className={cn(
                      'mono ml-auto font-semibold',
                      closed.realized_pnl >= 0 ? 'text-obsidian-cyan' : 'text-obsidian-copper',
                    )}
                  >
                    {signedMoney(closed.realized_pnl)}
                  </span>
                </div>
              </div>
            </div>
            <div className="mt-4 rounded-md border border-obsidian-border/60 bg-obsidian-surface/50 p-2.5 text-[10px] leading-relaxed text-obsidian-white/40">
              Statistics come from the persisted closed-trade journal. A Sharpe ratio is not shown
              because the engine does not compute one.
            </div>
          </div>
        </div>

        <div className="xl:col-span-8">
          <div className="bento-card h-full p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Open positions</h2>
              <Link to="/portfolio" className="flex items-center gap-1 text-[11px] text-obsidian-cyan hover:underline">
                Portfolio <ArrowRight size={11} />
              </Link>
            </div>
            {positions.length === 0 ? (
              <EmptyState
                icon={<CheckCircle2 size={20} />}
                title="No open positions"
                description="Nothing is exposed right now. New entries appear here as soon as the engine opens a position."
              />
            ) : (
              <div className="mt-3 overflow-x-auto">
                <table className="w-full min-w-[560px] text-left text-xs">
                  <thead>
                    <tr className="border-b border-obsidian-border/60 text-[10px] uppercase tracking-wider text-obsidian-white/35">
                      <th className="pb-1.5 pr-3 font-semibold">Symbol</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Qty</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Entry</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Stop</th>
                      <th className="pb-1.5 pr-3 text-right font-semibold">Risk</th>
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
                        <td className="py-2 pr-3 text-right">{position.quantity.toFixed(4)}</td>
                        <td className="py-2 pr-3 text-right">{money(position.entry_price)}</td>
                        <td className="py-2 pr-3 text-right text-obsidian-cyan">{money(position.stop_price)}</td>
                        <td className="py-2 pr-3 text-right">{money(position.risk_quote)}</td>
                        <td className="py-2 text-right text-obsidian-white/45">
                          {position.entry_time?.slice(11, 19) || '—'}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div className="xl:col-span-8">
          <div className="bento-card p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Tracked orders</h2>
              <Link to="/terminal" className="flex items-center gap-1 text-[11px] text-obsidian-cyan hover:underline">
                Terminal <ArrowRight size={11} />
              </Link>
            </div>
            {orders.length === 0 ? (
              <EmptyState
                icon={<CircleSlash size={20} />}
                title="No orders tracked"
                description="Orders the engine prepares, submits or reconciles are persisted here."
              />
            ) : (
              <div className="mt-3 overflow-x-auto">
                <table className="w-full min-w-[540px] text-left text-xs">
                  <thead>
                    <tr className="border-b border-obsidian-border/60 text-[10px] uppercase tracking-wider text-obsidian-white/35">
                      <th className="pb-1.5 pr-3 font-semibold">Client id</th>
                      <th className="pb-1.5 pr-3 font-semibold">Symbol</th>
                      <th className="pb-1.5 pr-3 font-semibold">Side</th>
                      <th className="pb-1.5 pr-3 font-semibold">Status</th>
                      <th className="pb-1.5 text-right font-semibold">Executed</th>
                    </tr>
                  </thead>
                  <tbody className="font-mono">
                    {orders.slice(0, 8).map((order) => (
                      <tr key={order.client_order_id} className="border-b border-obsidian-border/20">
                        <td className="py-2 pr-3 text-obsidian-white/60">{shortId(order.client_order_id)}</td>
                        <td className="py-2 pr-3 font-sans">{order.symbol}</td>
                        <td className="py-2 pr-3">
                          <span className={order.side.toUpperCase() === 'BUY' ? 'text-obsidian-cyan' : 'text-obsidian-copper'}>
                            {order.side.toUpperCase()}
                          </span>
                        </td>
                        <td className="py-2 pr-3">
                          <span className={cn('pill', statusPill(order.status))}>{order.status.replace(/_/g, ' ')}</span>
                        </td>
                        <td className="py-2 text-right">{order.executed_quantity}</td>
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
            <h2 className="text-sm font-bold">Operator controls</h2>
            <p className="mt-0.5 text-[11px] text-obsidian-white/40">
              These call the same marker primitives as the CLI and require the command bearer token.
            </p>
            <div className="mt-3 grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => void run('pause')}
                disabled={pending !== null || controls.paused}
                className="btn-secondary justify-center"
              >
                {pending === 'pause' ? <RefreshCw size={13} className="animate-spin" /> : <Pause size={13} />}
                Pause
              </button>
              <button
                type="button"
                onClick={() => void run('resume')}
                disabled={pending !== null || !controls.paused}
                className="btn-primary justify-center"
              >
                {pending === 'resume' ? <RefreshCw size={13} className="animate-spin" /> : <Play size={13} />}
                Resume
              </button>
            </div>
            <button
              type="button"
              onClick={() => navigate('/terminal')}
              className="btn-ghost mt-2 w-full justify-center border border-obsidian-border/70"
            >
              Open full terminal <ArrowRight size={12} />
            </button>
          </div>

          <div className="bento-card p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Server</h2>
              <span className="mono text-[10px] text-obsidian-white/35">v{health?.version ?? '—'}</span>
            </div>
            <dl className="mt-2.5 space-y-1.5 text-[11px]">
              <div className="flex justify-between gap-2">
                <dt className="text-obsidian-white/40">Execution</dt>
                <dd className={executionHosted ? 'text-obsidian-cyan' : 'text-obsidian-white/60'}>
                  {executionHosted ? 'hosted engine' : 'monitoring only'}
                </dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-obsidian-white/40">OAuth</dt>
                <dd className="text-obsidian-white/60">
                  {health?.auth_required ? 'required' : 'not configured'}
                </dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-obsidian-white/40">Monitoring source</dt>
                <dd className="text-obsidian-white/60">
                  {snapshot?.server?.monitoring_source ?? '—'}
                </dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-obsidian-white/40">Environment</dt>
                <dd className="text-obsidian-white/60">{snapshot?.environment ?? '—'}</dd>
              </div>
            </dl>
            {!executionHosted && (
              <Link
                to="/docs"
                className="mt-3 flex items-center gap-1.5 rounded-md border border-obsidian-copper/30 bg-obsidian-copper/5 px-2.5 py-2 text-[10px] leading-snug text-obsidian-copper transition-colors hover:bg-obsidian-copper/10"
              >
                <Wallet size={12} className="shrink-0" />
                <span>Set testnet credentials and start the engine host to enable order execution.</span>
              </Link>
            )}
          </div>
        </div>
      </div>

      {authRequired && !user && (
        <div className="bento-card flex flex-wrap items-center justify-between gap-3 border-obsidian-copper/40 p-4">
          <div className="flex items-center gap-2 text-xs text-obsidian-copper">
            <ShieldCheck size={15} /> OAuth is configured; sign in to keep preferences and audit your session.
          </div>
          <Link to="/login" className="btn-primary">
            Sign in
          </Link>
        </div>
      )}
    </div>
  );
}

function greeting(): string {
  const hour = new Date().getHours();
  if (hour < 5) return 'Working late';
  if (hour < 12) return 'Good morning';
  if (hour < 18) return 'Good afternoon';
  return 'Good evening';
}
