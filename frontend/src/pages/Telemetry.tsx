import { useSnapshot } from '@/hooks/useSnapshot';
import { HeartPulse } from 'lucide-react';

export default function Telemetry() {
  const { snapshot, loading, error } = useSnapshot();
  const controls = snapshot?.controls ?? { paused: false, killed: false, stop_requested: false };
  const env = snapshot?.environment ?? 'spot_testnet';
  const halted = snapshot?.halted ?? false;
  const generatedAt = snapshot?.generated_at ?? '';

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
        <HeartPulse size={32} className="mx-auto mb-3 text-obsidian-copper" />
        <h3 className="text-sm font-sora font-bold text-obsidian-white mb-1">Snapshot unavailable</h3>
        <p className="text-xs text-obsidian-white/60 font-mono">{error}</p>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <h2 className="text-lg font-sora font-bold tracking-tight">Rust Core Telemetry</h2>
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        <div className="bento-card p-4">
          <div className="text-xs text-obsidian-white/50 uppercase tracking-wider mb-1">Environment</div>
          <div className="text-xl font-mono font-bold text-obsidian-white">{env}</div>
        </div>
        <div className="bento-card p-4">
          <div className="text-xs text-obsidian-white/50 uppercase tracking-wider mb-1">Halted</div>
          <div className={`text-xl font-mono font-bold ${halted ? 'text-obsidian-copper' : 'text-obsidian-cyan'}`}>
            {halted ? 'YES' : 'NO'}
          </div>
        </div>
        <div className="bento-card p-4">
          <div className="text-xs text-obsidian-white/50 uppercase tracking-wider mb-1">Realized PnL</div>
          <div className="text-xl font-mono font-bold text-obsidian-white">
            ${(snapshot?.closed_trades.realized_pnl ?? 0).toFixed(2)}
          </div>
        </div>
        <div className="bento-card p-4">
          <div className="text-xs text-obsidian-white/50 uppercase tracking-wider mb-1">Closed Trades</div>
          <div className="text-xl font-mono font-bold text-obsidian-white">
            {snapshot?.closed_trades.count ?? 0}
          </div>
        </div>
      </div>
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <div className="lg:col-span-4 space-y-4">
          <div className="bento-card p-4 h-96">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Engine Controls</h3>
            <div className="space-y-3">
              {[
                { key: 'paused', active: controls.paused },
                { key: 'killed', active: controls.killed },
                { key: 'stop_requested', active: controls.stop_requested },
              ].map((item) => (
                <div key={item.key} className="flex items-center justify-between p-2 rounded border bg-obsidian-surface/50 border-obsidian-border/30">
                  <span className="text-xs text-obsidian-white/60 uppercase tracking-wider">{item.key}</span>
                  <span className={`text-xs font-bold font-mono ${item.active ? 'text-obsidian-copper' : 'text-obsidian-cyan'}`}>
                    {item.active ? 'ACTIVE' : 'CLEAR'}
                  </span>
                </div>
              ))}
              <div className="pt-2 border-t border-obsidian-border/30">
                <span className="text-[10px] text-obsidian-white/50 uppercase tracking-wider">Generated</span>
                <div className="text-xs font-mono text-obsidian-white/60 mt-1">{generatedAt.slice(11, 19)} UTC</div>
              </div>
            </div>
          </div>
        </div>
        <div className="lg:col-span-8 space-y-4">
          <div className="bento-card p-6">
            <h3 className="text-sm font-sora font-bold mb-4 text-obsidian-white/80">Order Lifecycle Pipeline</h3>
            <div className="flex items-center justify-between gap-2">
              {['WebSocket Ingest','Risk Check','Order Book Match','Fill Broadcast','State Persist'].map((s,i)=>(
                <div key={s} className="flex-1 text-center flex flex-col items-center gap-1 relative">
                  <div className="w-8 h-8 rounded-full bg-obsidian-container border border-obsidian-border flex items-center justify-center text-obsidian-cyan font-bold text-xs">{i+1}</div>
                  <div className="text-[10px] text-obsidian-white/60 font-sora uppercase tracking-wider">{s}</div>
                  {i<4 && <div className="absolute right-0 top-1/2 -translate-y-1/2 w-full h-[1px] bg-obsidian-border z-0" />}
                </div>
              ))}
            </div>
          </div>
          <div className="bento-card p-6 h-80">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Engine Log Stream</h3>
            <div className="h-full overflow-y-auto space-y-1 text-xs font-mono text-obsidian-white/60">
              {[1,2,3,4,5].map(i=>(
                <div key={i} className="flex gap-2">
                  <span className="text-obsidian-white/40">14:32:15.{100+i}</span>
                  <span className="text-obsidian-white/60">INFO</span>
                  <span>order matched client_id=0x{i}A{10+i} price=67,420.50 qty=0.045</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
