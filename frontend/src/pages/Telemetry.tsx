import { useEffect, useMemo, useRef, useState } from 'react';
import {
  Activity,
  Clock,
  Database,
  FileJson2,
  Gauge,
  HardDrive,
  HeartPulse,
  KeyRound,
  Radio,
  Server,
  ShieldCheck,
  type LucideIcon,
} from 'lucide-react';
import StatCard from '@/components/ui/StatCard';
import StatusDot from '@/components/ui/StatusDot';
import { labelColor, toneForLifecycle } from '@/components/ui/status';
import EmptyState from '@/components/ui/EmptyState';
import { PageSkeleton } from '@/components/ui/Skeleton';
import { useSnapshot } from '@/hooks/useSnapshot';
import { useStreamStatus } from '@/hooks/useStreamStatus';
import { useHealth } from '@/hooks/useHealth';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { timeAgo } from '@/lib/format';
import { cn } from '@/lib/cn';

interface StreamEvent {
  id: number;
  at: number;
  lifecycle: string;
  positions: number;
  orders: number;
  status: string;
}

function uptime(ms: number | undefined): string {
  if (ms == null || !Number.isFinite(ms)) {
    return '—';
  }
  const total = Math.floor(ms / 1000);
  const days = Math.floor(total / 86400);
  const hours = Math.floor((total % 86400) / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${minutes}m`;
  if (minutes > 0) return `${minutes}m ${String(seconds).padStart(2, '0')}s`;
  return `${seconds}s`;
}

/**
 * Records the snapshots this browser actually received, so the timeline shows
 * observed transport events rather than an invented server log.
 */
function useStreamTimeline(
  generatedAt: string | undefined,
  lifecycle: string,
  positions: number,
  orders: number,
  status: string,
): StreamEvent[] {
  const [events, setEvents] = useState<StreamEvent[]>([]);
  const lastKey = useRef<string | null>(null);
  const nextId = useRef(1);

  useEffect(() => {
    const key = `${generatedAt ?? '∅'}|${lifecycle}|${positions}|${orders}|${status}`;
    if (lastKey.current === key) {
      return;
    }
    lastKey.current = key;
    setEvents((current) =>
      [
        {
          id: nextId.current++,
          at: Date.now(),
          lifecycle,
          positions,
          orders,
          status,
        },
        ...current,
      ].slice(0, 12),
    );
  }, [generatedAt, lifecycle, positions, orders, status]);

  return events;
}

function Fact({
  icon: Icon,
  label,
  value,
  mono = true,
}: {
  icon: LucideIcon;
  label: string;
  value: string;
  mono?: boolean;
}) {
  return (
    <div className="flex items-start gap-2 rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 px-2.5 py-2">
      <Icon size={13} className="mt-0.5 shrink-0 text-obsidian-white/35" />
      <div className="min-w-0">
        <div className="text-[9px] uppercase tracking-[0.14em] text-obsidian-white/35">{label}</div>
        <div className={cn('mt-0.5 break-all text-[11px] text-obsidian-white/75', mono && 'mono')}>
          {value}
        </div>
      </div>
    </div>
  );
}

export default function Telemetry() {
  useDocumentTitle('Telemetry');
  const { snapshot, loading, error } = useSnapshot();
  const { status: streamStatus, updatedAt } = useStreamStatus();
  const { health, error: healthError } = useHealth();

  const controls = snapshot?.controls ?? { paused: false, killed: false, stop_requested: false };
  const lifecycle = snapshot?.server?.lifecycle ?? 'unknown';
  const tone = toneForLifecycle(lifecycle);
  const positions = snapshot?.positions ?? [];
  const orders = snapshot?.exchange.orders ?? [];
  const discrepancies = snapshot?.exchange.discrepancies ?? [];
  const protectiveMode = snapshot?.server?.protective_mode ?? 'Unknown';

  const timeline = useStreamTimeline(
    snapshot?.generated_at,
    lifecycle,
    positions.length,
    orders.length,
    streamStatus,
  );

  const facts = useMemo(
    () => [
      { icon: Server, label: 'Environment', value: snapshot?.environment ?? '—' },
      { icon: FileJson2, label: 'Schema version', value: `v${snapshot?.schema_version ?? 1}` },
      { icon: Activity, label: 'Monitoring source', value: snapshot?.server?.monitoring_source ?? '—' },
      { icon: HardDrive, label: 'State file', value: snapshot?.state_path ?? '—' },
      { icon: Database, label: 'Journal', value: snapshot?.journal_path ?? '—' },
      { icon: FileJson2, label: 'Config', value: snapshot?.config_path ?? '—' },
      { icon: KeyRound, label: 'OAuth', value: health?.auth_required ? 'required' : 'not configured' },
      {
        icon: ShieldCheck,
        label: 'Execution host',
        value: health?.execution_hosted ? 'hosted engine' : 'monitoring only',
      },
    ],
    [snapshot, health],
  );

  if (loading && !snapshot) {
    return <PageSkeleton />;
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold tracking-tight sm:text-2xl">Telemetry</h1>
          <p className="mt-0.5 text-xs text-obsidian-white/45">
            Server facts, transport health and the control markers the engine reads.
          </p>
        </div>
        <span className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-obsidian-white/45">
          <StatusDot
            tone={streamStatus === 'offline' ? 'danger' : streamStatus === 'live' ? 'ok' : 'warn'}
            pulse={streamStatus !== 'offline'}
          />
          {streamStatus} · snapshot {timeAgo(updatedAt ? new Date(updatedAt).toISOString() : null)}
        </span>
      </div>

      {error && (
        <div className="rounded-md border border-red-500/40 bg-red-500/10 px-3 py-2 text-[11px] text-red-300">
          Snapshot unavailable: {error}
        </div>
      )}
      {healthError && (
        <div className="rounded-md border border-obsidian-copper/40 bg-obsidian-copper/10 px-3 py-2 text-[11px] text-obsidian-copper">
          Health endpoint unavailable: {healthError}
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
          hint={snapshot?.halted ? 'halted flag set' : 'not halted'}
          icon={<HeartPulse size={15} />}
        />
        <StatCard
          label="Uptime"
          value={uptime(snapshot?.server?.uptime_ms)}
          hint={health?.version ? `server v${health.version}` : 'version unavailable'}
          icon={<Clock size={15} />}
        />
        <StatCard
          label="Protective mode"
          value={<span className="text-base">{protectiveMode}</span>}
          hint={positions.length === 0 ? 'nothing to protect' : `${positions.length} position(s) open`}
          icon={<ShieldCheck size={15} />}
          tone={protectiveMode === 'ProcessPolledUnattendedUnsafe' ? 'danger' : 'default'}
        />
        <StatCard
          label="Discrepancies"
          value={discrepancies.length}
          hint={discrepancies.length === 0 ? 'state and exchange agree' : 'resolve before resume'}
          icon={<Gauge size={15} />}
          tone={discrepancies.length > 0 ? 'danger' : 'default'}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div className="space-y-4 xl:col-span-7">
          <div className="bento-card p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Engine facts</h2>
              <span className="pill border-obsidian-border text-obsidian-white/40">
                read from snapshot
              </span>
            </div>
            <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
              {facts.map((fact) => (
                <Fact key={fact.label} icon={fact.icon} label={fact.label} value={fact.value} />
              ))}
            </div>
            <p className="mt-3 text-[10px] leading-relaxed text-obsidian-white/30">
              These paths prove where the server is reading state from. A monitoring-only server
              reports the files a hosted engine would write; it does not invent them.
            </p>
          </div>

          <div className="bento-card p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Control markers</h2>
              <span className="mono text-[10px] text-obsidian-white/35">
                updated {snapshot?.generated_at?.slice(11, 19) ?? '—'} UTC
              </span>
            </div>
            <div className="mt-3 space-y-2">
              {[
                { key: 'paused', active: controls.paused, note: 'New entries blocked; exits still allowed.' },
                { key: 'stop_requested', active: controls.stop_requested, note: 'Loop stops after the current tick.' },
                { key: 'killed', active: controls.killed, note: 'Entries blocked until a human clears the marker.' },
              ].map((item) => (
                <div
                  key={item.key}
                  className={cn(
                    'flex items-center justify-between gap-3 rounded-md border px-3 py-2',
                    item.active
                      ? 'border-obsidian-copper/50 bg-obsidian-copper/10'
                      : 'border-obsidian-border/60 bg-obsidian-surface/40',
                  )}
                >
                  <div>
                    <div className="mono text-[11px] font-semibold text-obsidian-white/80">
                      {item.key}
                    </div>
                    <div className="text-[10px] text-obsidian-white/40">{item.note}</div>
                  </div>
                  <span
                    className={cn(
                      'pill',
                      item.active
                        ? 'border-obsidian-copper/60 text-obsidian-copper'
                        : 'border-obsidian-border text-obsidian-white/35',
                    )}
                  >
                    {item.active ? 'active' : 'clear'}
                  </span>
                </div>
              ))}
              <div className="flex items-center justify-between rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 px-3 py-2">
                <div>
                  <div className="mono text-[11px] font-semibold text-obsidian-white/80">halted</div>
                  <div className="text-[10px] text-obsidian-white/40">
                    Set by the engine when reconciliation cannot be trusted.
                  </div>
                </div>
                <span
                  className={cn(
                    'pill',
                    snapshot?.halted
                      ? 'border-red-500/60 text-red-400'
                      : 'border-obsidian-border text-obsidian-white/35',
                  )}
                >
                  {snapshot?.halted ? 'active' : 'clear'}
                </span>
              </div>
            </div>
          </div>
        </div>

        <div className="space-y-4 xl:col-span-5">
          <div className="bento-card flex h-[26rem] flex-col p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">Observed stream events</h2>
              <span className="flex items-center gap-1 text-[9px] uppercase tracking-wider text-obsidian-white/30">
                <Radio size={10} /> this browser
              </span>
            </div>
            {timeline.length === 0 ? (
              <EmptyState
                icon={<Radio size={20} />}
                title="Waiting for the first snapshot"
                description="Every snapshot this tab receives is listed here with its arrival time."
              />
            ) : (
              <div className="mt-2 flex-1 space-y-1 overflow-y-auto pr-1">
                {timeline.map((event) => (
                  <div
                    key={event.id}
                    className="flex items-center gap-2 rounded border border-obsidian-border/40 px-2 py-1.5 text-[10px] animate-fade-in"
                  >
                    <span className="mono text-obsidian-white/35">
                      {new Date(event.at).toLocaleTimeString()}
                    </span>
                    <span className={cn('mono font-bold', labelColor(toneForLifecycle(event.lifecycle)))}>
                      {event.lifecycle}
                    </span>
                    <span className="mono ml-auto text-obsidian-white/45">
                      {event.positions}p · {event.orders}o
                    </span>
                    <span
                      className={cn(
                        'mono',
                        event.status === 'live'
                          ? 'text-obsidian-cyan'
                          : event.status === 'offline'
                            ? 'text-red-400'
                            : 'text-obsidian-white/40',
                      )}
                    >
                      {event.status}
                    </span>
                  </div>
                ))}
              </div>
            )}
            <p className="mt-2 border-t border-obsidian-border/50 pt-2 text-[10px] leading-relaxed text-obsidian-white/30">
              The server keeps its own structured log on disk. This panel only lists frames that
              actually reached this tab, which makes a stalled stream obvious.
            </p>
          </div>

          <div className="bento-card p-4">
            <h2 className="text-sm font-bold">What is not shown</h2>
            <ul className="mt-2 space-y-1 text-[10px] leading-relaxed text-obsidian-white/40">
              <li>· No internal latency histogram — the engine does not expose one.</li>
              <li>· No CPU or memory graph — read the process with your own tooling.</li>
              <li>· No synthetic log lines; fabricated telemetry would defeat the point.</li>
            </ul>
          </div>
        </div>
      </div>
    </div>
  );
}
