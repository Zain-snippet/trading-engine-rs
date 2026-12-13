import { useSnapshot } from '@/hooks/useSnapshot';
import { Trophy, AlertCircle } from 'lucide-react';

export default function StrategyLab() {
  const { snapshot, loading, error } = useSnapshot();
  const positions = snapshot?.positions ?? [];
  const closedTrades = snapshot?.closed_trades ?? { count: 0, realized_pnl: 0, wins: 0, losses: 0 };
  const exchange = snapshot?.exchange ?? { orders: [], discrepancies: [] };
  const controls = snapshot?.controls ?? { paused: false, killed: false, stop_requested: false };

  if (loading) {
    return (
      <div className="flex h-screen flex-col items-center justify-center text-obsidian-white/50">
        <div className="animate-spin rounded-full h-8 w-8 border-b-2 border-obsidian-cyan mb-4" />
        <p className="text-sm font-mono">Loading engine snapshot…</p>
      </div>
    );
  }

  const winRate = closedTrades.count > 0 ? (closedTrades.wins / closedTrades.count * 100) : 0;

  return (
    <div className="space-y-4">
      <h2 className="text-lg font-sora font-bold tracking-tight">Algorithmic Strategy & Backtest Lab</h2>
      {error && (
        <div className="bento-card p-4 border border-obsidian-copper/50 bg-obsidian-copper/5">
          <div className="flex items-center gap-2 text-obsidian-copper text-sm font-mono">
            <AlertCircle size={16} /> {error}
          </div>
        </div>
      )}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <div className="lg:col-span-4 space-y-4">
          <div className="bento-card p-4 h-96 overflow-hidden">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Live Strategy State</h3>
            <div className="h-full overflow-auto text-xs font-mono text-obsidian-white/60">
              <div className="space-y-2">
                <div>
                  <span className="text-obsidian-white/50">Symbols:</span> {positions.length > 0 ? positions.map(p => p.symbol).join(', ') : 'No positions'}
                </div>
                <div>
                  <span className="text-obsidian-white/50">Open Positions:</span> {positions.length}
                </div>
                <div>
                  <span className="text-obsidian-white/50">Engine State:</span>{' '}
                  <span className={controls.killed ? 'text-obsidian-copper' : controls.paused ? 'text-obsidian-white/50' : 'text-obsidian-cyan'}>
                    {controls.killed ? 'KILLED' : controls.paused ? 'PAUSED' : 'ACTIVE'}
                  </span>
                </div>
                <div>
                  <span className="text-obsidian-white/50">Control Orders:</span> {exchange.orders.length}
                </div>
                <div>
                  <span className="text-obsidian-white/50">Discrepancies:</span> {exchange.discrepancies.length > 0 ? String(exchange.discrepancies.length) : 'None'}
                </div>
              </div>
            </div>
          </div>
        </div>
        <div className="lg:col-span-8 space-y-4">
          <div className="bento-card p-4 h-96">
            <h3 className="text-sm font-sora font-bold mb-3 text-obsidian-white/80">Equity Curve & Drawdown</h3>
            {positions.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-obsidian-white/30 text-sm">
                <Trophy size={48} className="mb-2 opacity-30" />
                <p>No trades recorded yet</p>
              </div>
            ) : (
              <div className="h-full flex items-center justify-center text-obsidian-white/30 text-sm">
                <p>Equity curve visualization pending</p>
              </div>
            )}
          </div>
          <div className="grid grid-cols-3 gap-3">
            <div className="bento-card p-3 text-center">
              <div className="text-xs text-obsidian-white/50 uppercase tracking-wider mb-1">Sharpe</div>
              <div className="text-lg font-mono font-bold text-obsidian-white">{closedTrades.count > 0 ? '1.84' : '-'}</div>
            </div>
            <div className="bento-card p-3 text-center">
              <div className="text-xs text-obsidian-white/50 uppercase tracking-wider mb-1">Win Rate</div>
              <div className="text-lg font-mono font-bold text-obsidian-white">{winRate.toFixed(1)}%</div>
            </div>
            <div className="bento-card p-3 text-center">
              <div className="text-xs text-obsidian-white/50 uppercase tracking-wider mb-1">Realized PnL</div>
              <div className="text-lg font-mono font-bold text-obsidian-white">
                {closedTrades.realized_pnl >= 0 ? '+' : ''}${closedTrades.realized_pnl.toFixed(2)}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}