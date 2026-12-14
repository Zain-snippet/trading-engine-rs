import { useSnapshot } from '@/hooks/useSnapshot';
import { Outlet, useNavigate } from 'react-router-dom';
import {
  LayoutDashboard,
  Terminal,
  Activity,
  Layout,
  Mail,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
} from 'lucide-react';

const routes = [
  { path: '/', label: 'Hero', icon: LayoutDashboard },
  { path: '/terminal', label: 'Terminal', icon: Terminal },
  { path: '/telemetry', label: 'Telemetry', icon: Activity },
  { path: '/strategy-lab', label: 'Strategy Lab', icon: Layout },
  { path: '/portfolio', label: 'Portfolio Ledger', icon: Mail },
];

/// Presentation for the engine's *actual* protective mode. `ExchangeNative` is
/// the only mode that keeps positions protected while the process is offline, so
/// it is the only one shown as reassuring.
function protectiveBadge(mode: string) {
  switch (mode) {
    case 'ExchangeNative':
      return {
        label: 'Exchange-native protection',
        className: 'border-obsidian-cyan/40 text-obsidian-cyan',
        Icon: ShieldCheck,
        unsafe: false,
      };
    case 'ProcessPolledUnattendedUnsafe':
      return {
        label: 'Process-polled · unattended (unsafe)',
        className: 'border-red-500/70 text-red-400',
        Icon: ShieldAlert,
        unsafe: true,
      };
    case 'ProcessPolled':
      return {
        label: 'Process-polled protection',
        className: 'border-obsidian-copper/60 text-obsidian-copper',
        Icon: ShieldAlert,
        unsafe: false,
      };
    case 'NoOpenPositions':
      return {
        label: 'No open positions',
        className: 'border-obsidian-border text-obsidian-white/50',
        Icon: ShieldCheck,
        unsafe: false,
      };
    default:
      return {
        label: `Protection: ${mode}`,
        className: 'border-obsidian-border text-obsidian-white/50',
        Icon: ShieldAlert,
        unsafe: false,
      };
  }
}

export default function AppLayout() {
  const navigate = useNavigate();
  const { snapshot } = useSnapshot();

  const statusText = snapshot?.controls.killed ? 'KILLED' :
    snapshot?.controls.paused ? 'PAUSED' : 'LIVE';

  const protection = protectiveBadge(snapshot?.server?.protective_mode ?? 'Unknown');

  return (
    <div className="min-h-screen bg-obsidian-black text-obsidian-white font-sora">
      <header className="border-b border-obsidian-border bg-obsidian-black/50 backdrop-blur sticky top-0 z-20">
        <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8">
          <div className="flex items-center justify-between h-16">
            <div className="flex items-center gap-3">
              <div className="w-8 h-8 rounded bg-obsidian-copper flex items-center justify-center text-obsidian-black font-bold text-xs">
                TE
              </div>
              <span className="font-bold text-xl tracking-tight">Trading<span className="text-obsidian-cyan">Engine</span></span>
            </div>
            <nav className="hidden md:flex items-center gap-8 text-sm font-medium">
              {routes.map((route) => (
                <button
                  key={route.path}
                  onClick={() => navigate(route.path)}
                  className="flex items-center gap-2 px-3 py-2 rounded hover:bg-obsidian-border/50 hover:text-obsidian-white transition transition-colors"
                >
                  <route.icon size={14} className="text-obsidian-white/60" />
                  {route.label}
                </button>
              ))}
            </nav>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-y-1 px-2 py-2 text-xs font-mono">
            <div className="flex items-center gap-2 text-obsidian-white/60">
              <span className={`w-2 h-2 rounded-full ${snapshot?.controls.paused || snapshot?.controls.killed ? 'bg-obsidian-copper animate-pulse' : 'bg-obsidian-cyan'}`} />
              <span>{statusText}</span>
              <span className="w-px h-3 bg-obsidian-border mx-1"></span>
              <span>{snapshot?.environment ?? '—'}</span>
              <span className="w-px h-3 bg-obsidian-border mx-1"></span>
              <span>{snapshot?.server?.uptime_ms != null ? new Date(snapshot.server.uptime_ms).toISOString().substr(11, 8) : '—'}</span>
            </div>
            <div className="flex items-center gap-3">
              <span
                className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 ${protection.className} ${protection.unsafe ? 'animate-pulse' : ''}`}
                title="Engine protective mode as reported by the server"
              >
                <protection.Icon size={12} />
                {protection.label}
              </span>
              <span className="flex items-center gap-2 text-obsidian-white/50">
                <RefreshCw size={12} className="animate-spin" />
                <span>Streaming via WS + HTTP poll</span>
              </span>
            </div>
          </div>
        </div>
      </header>

      {protection.unsafe && (
        <div className="border-b border-red-500/40 bg-red-500/10 text-red-300 text-xs font-mono">
          <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-2 flex items-center gap-2">
            <ShieldAlert size={14} />
            <span>
              Open positions are protected only by this process polling prices. No engine process is
              running, so a stop will not execute until it restarts. Restart the trading loop or place
              an exchange-native stop order.
            </span>
          </div>
        </div>
      )}

      <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-6">
        <Outlet context={{ snapshot }} />
      </div>
    </div>
  );
}
