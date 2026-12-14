import { useSnapshot } from '@/hooks/useSnapshot';
import { Outlet, useNavigate } from 'react-router-dom';
import { LayoutDashboard, Terminal, Activity, Layout, Mail, RefreshCw } from 'lucide-react';

const routes = [
  { path: '/', label: 'Hero', icon: LayoutDashboard },
  { path: '/terminal', label: 'Terminal', icon: Terminal },
  { path: '/telemetry', label: 'Telemetry', icon: Activity },
  { path: '/strategy-lab', label: 'Strategy Lab', icon: Layout },
  { path: '/portfolio', label: 'Portfolio Ledger', icon: Mail },
];

export default function AppLayout() {
  const navigate = useNavigate();
  const { snapshot } = useSnapshot();

  const statusText = snapshot?.controls.killed ? 'KILLED' :
    snapshot?.controls.paused ? 'PAUSED' : 'LIVE';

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
          <div className="flex items-center justify-between px-2 py-2 text-xs font-mono">
            <div className="flex items-center gap-2 text-obsidian-white/60">
              <span className={`w-2 h-2 rounded-full ${snapshot?.controls.paused || snapshot?.controls.killed ? 'bg-obsidian-copper animate-pulse' : 'bg-obsidian-cyan'}`} />
              <span>{statusText}</span>
              <span className="w-px h-3 bg-obsidian-border mx-1"></span>
              <span>{snapshot?.environment ?? '—'}</span>
              <span className="w-px h-3 bg-obsidian-border mx-1"></span>
              <span>{snapshot?.server?.uptime_ms != null ? new Date(snapshot.server.uptime_ms).toISOString().substr(11, 8) : '—'}</span>
            </div>
            <div className="flex items-center gap-2 text-obsidian-white/50">
              <RefreshCw size={12} className="animate-spin" />
              <span>Streaming via WS + HTTP poll</span>
            </div>
          </div>
        </div>
      </header>

      <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-6">
        <Outlet context={{ snapshot }} />
      </div>
    </div>
  );
}
