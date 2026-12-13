export default function Telemetry() {
  return (
    <div className="space-y-4">
      <h2 className="text-lg font-sora font-bold tracking-tight">Rust Core Telemetry</h2>
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        {[['p50','12.4µs'],['p95','34.1µs'],['p99','89.7µs'],['orders/sec','41.2K']].map(([label, val]) => (
          <div key={label} className="bento-card p-4">
            <div className="text-xs text-obsidian-white/50 uppercase tracking-wider mb-1">{label}</div>
            <div className="text-2xl font-mono font-bold text-obsidian-white">{val}</div>
          </div>
        ))}
      </div>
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
  );
}