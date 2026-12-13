import { Zap } from 'lucide-react';

export default function Terminal() {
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
              <button className="w-full flex items-center justify-center gap-2 py-2 rounded bg-obsidian-copper text-obsidian-surface font-bold text-sm hover:bg-obsidian-white/90 transition group">
                <Zap size={14} className="group-hover:animate-pulse" /> SUBMIT ORDER
              </button>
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
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Order Book Ladder</h3>
            <div className="space-y-1 text-xs">
              <div className="grid grid-cols-[1fr_40px_40px] gap-2 text-obsidian-white/50 border-b border-obsidian-border/30 pb-1">
                <span>ASKS</span><span className="text-right mono">QTY</span><span className="text-right mono">PRICE</span>
              </div>
              {[1,2,3,4,5].map(i => (
                <div key={i} className="grid grid-cols-[1fr_40px_40px] gap-2 text-obsidian-white/70 hover:bg-obsidian-border/30 rounded px-1 py-0.5">
                  <div className="w-full h-1 bg-obsidian-cyan/20 rounded" style={{width: `${20+i*10}%`}} />
                  <span className="text-right mono text-obsidian-white/60">1.23</span>
                  <span className="text-right mono text-obsidian-cyan">67,510</span>
                </div>
              ))}
              <div className="h-2 my-2 bg-gradient-to-b from-obsidian-copper/30 to-obsidian-cyan/30 rounded" />
              <div className="grid grid-cols-[1fr_40px_40px] gap-2 text-obsidian-white/50 border-t border-obsidian-border/30 pt-1">
                <span>BIDS</span><span className="text-right mono">QTY</span><span className="text-right mono">PRICE</span>
              </div>
              {[1,2,3,4,5].map(i => (
                <div key={`b${i}`} className="grid grid-cols-[1fr_40px_40px] gap-2 text-obsidian-white/70 hover:bg-obsidian-border/30 rounded px-1 py-0.5">
                  <div className="w-full h-1 bg-obsidian-copper/20 rounded" style={{width: `${20+i*10}%`}} />
                  <span className="text-right mono text-obsidian-white/60">2.45</span>
                  <span className="text-right mono text-obsidian-copper">67,380</span>
                </div>
              ))}
            </div>
          </div>
          <div className="bento-card p-4 h-64">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Trade Tape</h3>
            <div className="space-y-1.5 text-xs font-mono">
              {[1,2,3,4,5,6,7,8,9,10].map(i => (
                <div key={i} className="flex justify-between text-obsidian-white/70">
                  <span className="text-obsidian-white/50">14:32:15.123</span>
                  <span className={`text-obsidian-${i%2?'copper':'cyan'}`}>BUY</span>
                  <span className="text-right">67,420.50</span>
                  <span className="text-right">0.045</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}