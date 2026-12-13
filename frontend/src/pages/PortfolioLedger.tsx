import { CheckCircle2, AlertCircle } from 'lucide-react';
import { useSnapshot } from '@/hooks/useSnapshot';
import type { PersistedPosition } from '@/types';

export default function PortfolioLedger() {
  const { snapshot, loading, error } = useSnapshot();
  const positions: PersistedPosition[] = snapshot?.positions ?? [];
  const closed = snapshot?.closed_trades ?? { count: 0, realized_pnl: 0, wins: 0, losses: 0 };
  const risk = snapshot?.risk ?? { day: null, day_start_equity: null, paused_day: null };
  const halted = snapshot?.halted ?? false;

  const netLiq = (risk.day_start_equity ?? 10000) + closed.realized_pnl;
  const available = Math.max(0, netLiq - 429.2);
  const unrealized = positions.reduce((sum, p) => sum + p.risk_quote, 0);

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
        <AlertCircle size={32} className="mx-auto mb-3 text-obsidian-copper" />
        <h3 className="text-sm font-sora font-bold text-obsidian-white mb-1">Snapshot unavailable</h3>
        <p className="text-xs text-obsidian-white/60 font-mono">{error}</p>
        <button
          onClick={() => window.location.reload()}
          className="mt-4 px-4 py-1.5 rounded border border-obsidian-border text-xs font-bold text-obsidian-cyan hover:bg-obsidian-border/50 transition"
        >
          Retry
        </button>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <h2 className="text-lg font-sora font-bold tracking-tight">Portfolio, Open Orders & Atomic Ledger</h2>
        {halted && (
          <span className="flex items-center gap-1 px-2 py-0.5 rounded bg-obsidian-copper/10 text-obsidian-copper text-xs font-bold border border-obsidian-copper/30">
            ENGINE HALTED
          </span>
        )}
      </div>
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4 mb-4">
        <div className="bento-card p-4">
          <div className="text-xs text-obsidian-white/50 uppercase tracking-wider">Net Liquidation</div>
          <div className="text-2xl font-mono font-bold text-obsidian-white">${netLiq.toFixed(2)}</div>
          <div className={`text-xs font-mono ${closed.realized_pnl >= 0 ? 'text-obsidian-cyan' : 'text-obsidian-copper'}`}>
            {closed.realized_pnl >= 0 ? '+' : ''}{closed.realized_pnl.toFixed(2)}
          </div>
        </div>
        <div className="bento-card p-4">
          <div className="text-xs text-obsidian-white/50 uppercase tracking-wider">Available Margin</div>
          <div className="text-2xl font-mono font-bold text-obsidian-white">${available.toFixed(2)}</div>
          <div className="text-xs font-mono text-obsidian-white/70">Simulated</div>
        </div>
        <div className="bento-card p-4">
          <div className="text-xs text-obsidian-white/50 uppercase tracking-wider">Unrealized PnL</div>
          <div className="text-2xl font-mono font-bold text-obsidian-white">${unrealized.toFixed(2)}</div>
          <div className={`text-xs font-mono ${unrealized >= 0 ? 'text-obsidian-cyan' : 'text-obsidian-copper'}`}>
            {unrealized >= 0 ? '+' : ''}{unrealized.toFixed(2)}
          </div>
        </div>
      </div>
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <div className="lg:col-span-5 space-y-4">
          <div className="bento-card p-4 h-80">
            <div className="flex items-center justify-between mb-3">
              <h3 className="text-sm font-sora font-bold text-obsidian-white/80">Active Positions</h3>
              <span className="text-[10px] font-bold uppercase text-obsidian-white/50">{positions.length}</span>
            </div>
            {positions.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-obsidian-white/40 text-sm">
                <CheckCircle2 size={24} className="mb-2 opacity-50" />
                <p>No open positions</p>
              </div>
            ) : (
              <div className="space-y-2 text-xs font-mono overflow-y-auto max-h-[calc(100%-4rem)]">
                {positions.map((p) => (
                  <div key={p.symbol} className="flex justify-between items-center p-2 rounded border border-obsidian-border bg-obsidian-surface/50">
                    <div>
                      <div className="text-obsidian-white font-bold">{p.symbol}</div>
                      <div className="text-[10px] text-obsidian-white/50 uppercase tracking-wider">entry {p.entry_time.slice(11, 19)}</div>
                    </div>
                    <div className="text-right">
                      <div className="text-obsidian-white/70">{p.quantity.toFixed(4)}</div>
                      <div className="text-obsidian-white">${p.entry_price.toFixed(2)}</div>
                      <div className="text-obsidian-cyan">stop ${p.stop_price.toFixed(2)}</div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
        <div className="lg:col-span-7 space-y-4">
          <div className="flex gap-2 border-b border-obsidian-border pb-2">
            <button className="text-xs font-bold text-obsidian-cyan border-b-2 border-obsidian-cyan pb-1">Execution Fill History</button>
            <button className="text-xs font-bold text-obsidian-white/50">Open Orders</button>
          </div>
          <div className="bento-card p-4 h-80 overflow-y-auto">
            <table className="w-full text-xs font-mono border-collapse">
              <thead>
                <tr className="text-obsidian-white/40 border-b border-obsidian-border/30">
                  <th className="text-left pb-1">Symbol</th>
                  <th className="text-left pb-1">Side</th>
                  <th className="text-right pb-1">Entry</th>
                  <th className="text-right pb-1">PnL</th>
                  <th className="text-left pb-1">Reason</th>
                </tr>
              </thead>
              <tbody>
                {positions.length > 0 ? (
                  positions.map((p) => (
                    <tr key={p.client_order_id || p.symbol} className="border-b border-obsidian-border/10 hover:bg-obsidian-border/30">
                      <td className="text-obsidian-white/70 pb-1">{p.symbol}</td>
                      <td className="pb-1 text-obsidian-cyan">BUY</td>
                      <td className="text-right pb-1 text-obsidian-white">${p.entry_price.toFixed(2)}</td>
                      <td className="text-right pb-1 text-obsidian-white">${p.risk_quote.toFixed(2)}</td>
                      <td className="pb-1 text-obsidian-white/60">open</td>
                    </tr>
                  ))
                ) : (
                  <tr>
                    <td colSpan={5} className="text-obsidian-white/50 pb-1 text-center">No closed trades</td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  );
}
