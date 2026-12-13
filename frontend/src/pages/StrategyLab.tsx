export default function StrategyLab() {
  return (
    <div className="space-y-4">
      <h2 className="text-lg font-sora font-bold tracking-tight">Algorithmic Strategy & Backtest Lab</h2>
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <div className="lg:col-span-4 space-y-4">
          <div className="bento-card p-4 h-96 overflow-hidden">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Strategy Config (TOML)</h3>
            <div className="h-full overflow-auto text-xs font-mono text-obsidian-white/60">
              {[
                '[[symbol]]',
                'symbol = "ETH/USDT"',
                'entry_n = 55',
                'exit_n = 50',
                'stop_mult = 2.0',
                '',
                'risk_per_trade = 0.01',
                'daily_loss_cap = 0.03',
                'poll_s = 60',
              ].join('\n')}
            </div>
          </div>
        </div>
        <div className="lg:col-span-8 space-y-4">
          <div className="bento-card p-4 h-96">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Equity Curve & Drawdown</h3>
            <div className="h-full flex items-center justify-center text-obsidian-white/30 text-sm">Multi-layered equity curve</div>
          </div>
          <div className="grid grid-cols-3 gap-3">
            {[['Sharpe','1.84'],['Win Rate','62%'],['Max DD','-8.4%']].map(([l,v])=>(
              <div key={l} className="bento-card p-3">
                <div className="text-xs text-obsidian-white/50 uppercase tracking-wider">{l}</div>
                <div className="text-lg font-mono font-bold text-obsidian-white">{v}</div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}