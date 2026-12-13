import { useSnapshot } from '@/hooks/useSnapshot';
import { Zap, RefreshCw } from 'lucide-react';

export default function Terminal() {
  const { snapshot, loading, error } = useSnapshot();
  const orders = snapshot?.exchange.orders ?? [];
  const discrepancies = snapshot?.exchange.discrepancies ?? [];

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

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <h2 className="text-lg font-sora font-bold tracking-tight">Live Execution & Matching Terminal</h2>
        <div className="flex items-center gap-2 text-xs text-obsidian-white/50">
          <span className="flex items-center gap-1 text-obsidian-cyan"><Zap size={10} /> REAL-TIME</span>
          <span className="w-px h-4 bg-obsidian-border"></span>
          <span>BTC/USDT</span>
          <span className="w-px h-4 bg-obsidian-border"></span>
          <span className="text-obsidian-copper font-mono">67,420.50</span>
        </div>
      </div>
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <div className="lg:col-span-4 space-y-4">
          <div className="bento-card p-4">
            <h3 className="text-sm font-sora font-bold mb-3 flex items-center gap-2 text-obsidian-white/80">Order Ticket</h3>
            <div className="space-y-3">
              <div className="flex gap-1 bg-obsidian-surface rounded border border-obsidian-border p-1">
                {['Limit', 'Market', 'IOC', 'FOK'].map((t) => (
                  <button key={t} className="px-2 py-1 text-xs font-bold rounded text-obsidian-white/70 hover:text-obsidian-white hover:bg-obsidian-border transition">
                    {t}
                  </button>
                ))}
              </div>
              <div>
                <label className="text-xs text-obsidian-white/50 uppercase tracking-wider block mb-1">Price Offset (bps)</label>
                <input type="range" min="-50" max="50" value="0" className="w-full accent-obsidian-copper" />
                <div className="flex justify-between text-xs text-obsidian-white/50 mt-1">
                  <span>-50 bps</span>
                  <span className="font-mono text-obsidian-cyan">0 bps</span>
                  <span>+50 bps</span>
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="text-xs text-obsidian-white/50 uppercase tracking-wider block mb-1">Size</label>
                  <input type="number" step="0.001" className="w-full bg-obsidian-surface border border-obsidian-border rounded px-2 py-1 text-sm font-mono text-obsidian-white outline-none focus:border-obsidian-copper" placeholder="0.000" />
                </div>
                <div>
                  <label className="text-xs text-obsidian-white/50 uppercase tracking-wider block mb-1">Fee</label>
                  <div className="text-sm font-mono text-obsidian-white/70">~0.01%</div>
                </div>
              </div>
              <button className="w-full flex items-center justify-center gap-2 py-2 rounded bg-obsidian-copper text-obsidian-surface font-bold text-sm hover:bg-obsidian-white/90 transition group opacity-50 cursor-not-allowed">
                <Zap size={14} className="group-hover:animate-pulse" /> SUBMIT ORDER
              </button>
              <p className="text-[10px] text-obsidian-white/40 font-mono text-center mt-2">Order submission is operator-only via Rust CLI</p>
            </div>
          </div>
        </div>
        <div className="lg:col-span-5 space-y-4">
          <div className="bento-card p-4 h-96">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Depth-of-Market Curve</h3>
            <div className="h-full flex items-center justify-center text-obsidian-white/30 text-sm">Volumetric DOM rendering</div>
          </div>
          <div className="bento-card p-4 h-72">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Price / Candlestick Chart</h3>
            <div className="h-full flex items-center justify-center text-obsidian-white/30 text-sm">TradingView lightweight-charts</div>
          </div>
        </div>
        <div className="lg:col-span-3 space-y-4">
          <div className="bento-card p-4">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Exchange Orders</h3>
            {orders.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-obsidian-white/40 text-sm">
                <p>No tracked orders</p>
              </div>
            ) : (
              <div className="space-y-1 text-xs overflow-y-auto max-h-[calc(100%-4rem)]">
                {orders.map((o) => (
                  <div key={o.client_order_id} className="flex justify-between items-center p-1.5 rounded border border-obsidian-border/30 bg-obsidian-surface/30">
                    <div className="flex flex-col">
                      <div className="text-obsidian-white/70 font-mono">{o.client_order_id}</div>
                      <div className="text-[10px] text-obsidian-white/50">{o.symbol}</div>
                    </div>
                    <div className="text-right">
                      <div className={`text-xs font-mono ${o.status === 'filled' ? 'text-obsidian-cyan' : o.status === 'rejected' || o.status === 'expired_in_match' ? 'text-obsidian-copper' : 'text-obsidian-white/70'}`}>
                        {o.status}
                      </div>
                      <div className="text-[10px] text-obsidian-white/50 font-mono">{o.executed_quantity}/{o.requested_quantity}</div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
          {discrepancies.length > 0 && (
            <div className="bento-card p-4 h-48 border border-obsidian-copper/50 bg-obsidian-copper/5">
              <h3 className="text-xs font-sora font-bold text-obsidian-copper mb-2 uppercase tracking-wider">Reconciliation Discrepancies</h3>
              <div className="space-y-1 text-xs font-mono text-obsidian-white/70">
                {discrepancies.map((d) => (
                  <div key={`${d.symbol}-${d.observed_at_ms}`} className="flex justify-between">
                    <span>{d.symbol}</span>
                    <span className="text-obsidian-copper">{d.reason}</span>
                  </div>
                ))}
              </div>
            </div>
          )}
          <div className="bento-card p-4 h-64">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Trade Tape</h3>
            <div className="space-y-1.5 text-xs font-mono overflow-y-auto max-h-[calc(100%-4rem)]">
              {orders.slice().reverse().map((o) => (
                <div key={o.client_order_id} className="flex justify-between text-obsidian-white/70">
                  <span className="text-obsidian-white/50">{o.signal_candle ? new Date(parseInt(o.signal_candle)).toLocaleTimeString() : '--:--:--'}</span>
                  <span className={`text-obsidian-${o.side === 'BUY' ? 'cyan' : 'copper'}`}>{o.side}</span>
                  <span className="text-right">${o.executed_quantity}</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
