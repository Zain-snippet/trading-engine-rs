export default function PortfolioLedger() {
  return (
    <div className="space-y-4">
      <h2 className="text-lg font-sora font-bold tracking-tight">Portfolio, Open Orders & Atomic Ledger</h2>
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4 mb-4">
        {[
          ['Net Liquidation','$10,241.30','+0.4%'],
          ['Available Margin','$9,812.10','—'],
          ['Unrealized PnL','$+429.20','+4.4%'],
        ].map(([l,v,c])=>(
          <div key={l} className="bento-card p-4">
            <div className="text-xs text-obsidian-white/50 uppercase tracking-wider">{l}</div>
            <div className="text-2xl font-mono font-bold text-obsidian-white">{v}</div>
            <div className={`text-xs font-mono ${c.startsWith('+')?'text-obsidian-cyan':'text-obsidian-copper'}`}>{c}</div>
          </div>
        ))}
      </div>
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <div className="lg:col-span-5 space-y-4">
          <div className="bento-card p-4 h-80">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Active Positions</h3>
            <div className="space-y-2 text-xs font-mono">
              {[['ETH/USDT','0.45','$3,420.10','$+124.50'],['BTC/USDT','0.012','$809.05','$-8.10']].map(([s,q,p,pnl])=>(
                <div key={s} className="flex justify-between items-center p-2 rounded border border-obsidian-border bg-obsidian-surface/50">
                  <span>{s}</span>
                  <div className="text-right">
                    <div className="text-obsidian-white/70">{q}</div>
                    <div className="text-obsidian-white">{p}</div>
                    <div className="text-obsidian-cyan">{pnl}</div>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>
        <div className="lg:col-span-7 space-y-4">
          <div className="flex gap-2 border-b border-obsidian-border pb-2">
            <button className="text-xs font-bold text-obsidian-cyan border-b-2 border-obsidian-cyan pb-1">Open Orders</button>
            <button className="text-xs font-bold text-obsidian-white/50">Execution Fill History</button>
          </div>
          <div className="bento-card p-4 h-80 overflow-y-auto">
            <table className="w-full text-xs font-mono border-collapse">
              <thead>
                <tr className="text-obsidian-white/40 border-b border-obsidian-border/30">
                  <th className="text-left pb-1">ID</th><th className="text-left pb-1">Symbol</th><th className="text-left pb-1">Side</th><th className="text-right pb-1">Price</th><th className="text-right pb-1">Qty</th><th className="text-left pb-1">Status</th>
                </tr>
              </thead>
              <tbody>
                {[['0x4A2F','ETH/USDT','BUY','3,420.10','0.450','Filled'],['0x4A30','BTC/USDT','SELL','67,420.50','0.012','Open']].map((r,i)=>(
                  <tr key={i} className="border-b border-obsidian-border/10 hover:bg-obsidian-border/30">
                    <td className="text-obsidian-white/60 pb-1">{r[0]}</td>
                    <td className="text-obsidian-white/70 pb-1">{r[1]}</td>
                    <td className={`pb-1 ${r[2]==='BUY'?'text-obsidian-cyan':'text-obsidian-copper'}`}>{r[2]}</td>
                    <td className="text-right pb-1 text-obsidian-white">{r[3]}</td>
                    <td className="text-right pb-1 text-obsidian-white">{r[4]}</td>
                    <td className="pb-1 text-obsidian-white/60">{r[5]}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  );
}