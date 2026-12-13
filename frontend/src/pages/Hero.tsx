import { Code2, Play, Network, ShieldCheck, Flame } from 'lucide-react';

const FEATURES = [
  { title: 'Order Matching Core', desc: 'Deterministic sub-microsecond FIFO/LIFO matching with price-time priority.', icon: Code2 },
  { title: 'Kernel-Bypass NIC Bindings', desc: 'Direct NIC access for zero-copy market data ingestion.', icon: Network },
  { title: 'Pre-Trade Risk Engine', desc: 'Position limits, daily loss caps, and exposure gates enforced before match.', icon: ShieldCheck },
  { title: 'Strategy Backtest Lab', desc: 'Causal backtesting with equity curves, drawdown, Sharpe, and max DD.', icon: Flame },
];

export default function Hero() {
  return (
    <div className="space-y-6">
      <div className="bento-card p-6">
        <div className="flex flex-col md:flex-row md:items-center gap-6">
          <div className="flex-1">
            <h2 className="text-3xl font-sora font-bold tracking-tight text-obsidian-white mb-2">Deterministic Sub-Microsecond Order Matching in Rust</h2>
            <p className="text-obsidian-white/70 text-sm leading-relaxed">
              Engineered for quantitative execution and low-latency order matching. Zero-allocation hot path,
              kernel-bypass NIC bindings, and a pre-trade risk gate that validates every order before it reaches the book.
            </p>
            <div className="mt-6 flex gap-3">
              <button className="flex items-center gap-2 px-4 py-2 rounded bg-obsidian-copper text-obsidian-surface text-xs font-bold hover:bg-obsidian-white/90 transition">
                <Play size={14} /> Launch Terminal
              </button>
              <button className="px-4 py-2 rounded border border-obsidian-border text-xs font-bold hover:bg-obsidian-border/50 transition">
                Architecture Docs
              </button>
            </div>
          </div>
          <div className="w-full md:w-1/2 relative h-64 bg-obsidian-surface/50 border border-obsidian-border rounded-lg overflow-hidden flex items-center justify-center">
            <div className="text-center opacity-50">
              <Code2 size={48} className="mx-auto mb-2" />
              <div className="text-xs uppercase tracking-widest text-obsidian-white/50">Exploded Kernel Architecture</div>
            </div>
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        {FEATURES.map((f) => {
          const Icon = f.icon;
          return (
            <div key={f.title} className="bento-card p-4 hover:border-obsidian-copper/50 transition">
              <div className="w-8 h-8 rounded bg-obsidian-surface border border-obsidian-border flex items-center justify-center mb-3 text-obsidian-cyan">
                <Icon size={16} />
              </div>
              <h3 className="text-sm font-sora font-bold text-obsidian-white mb-1">{f.title}</h3>
              <p className="text-xs text-obsidian-white/60 leading-relaxed">{f.desc}</p>
            </div>
          );
        })}
      </div>

      <div className="bento-card p-6">
        <h3 className="text-sm font-sora font-bold text-obsidian-white mb-4 uppercase tracking-wider text-obsidian-white/60">Core Stack</h3>
        <div className="flex gap-2 flex-wrap">
          {['Rust 2021', 'tokio', 'serde', 'reqwest', 'Tailwind CSS', 'Vite', 'React', 'TypeScript'].map((s) => (
            <span key={s} className="px-2.5 py-1 rounded text-xs font-mono border border-obsidian-border text-obsidian-white/70 bg-obsidian-surface/50">
              {s}
            </span>
          ))}
        </div>
      </div>
    </div>
  );
}