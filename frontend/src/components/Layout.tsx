import { useLocation } from 'react-router-dom';
import { useState } from 'react';
import { useEffect, useRef } from 'react';
import { Activity, TrendingUp, Layers, Settings, HeartPulse, HardDrive, Play } from 'lucide-react';
import { useSnapshot } from '@/hooks/useSnapshot';

const NAV = [
  { path: '/', label: 'Hero Overview', icon: Layers },
  { path: '/terminal', label: 'Live Execution Terminal', icon: Activity },
  { path: '/telemetry', label: 'Rust Core Telemetry', icon: HeartPulse },
  { path: '/strategy-lab', label: 'Strategy & Backtest Lab', icon: Activity },
  { path: '/portfolio', label: 'Portfolio & Atomic Ledger', icon: TrendingUp },
];

export default function Layout({ children }: { children: React.ReactNode }) {
  const location = useLocation();
  const [collapsed, setCollapsed] = useState(false);
  const sparkRef = useRef<HTMLCanvasElement>(null!);
  const { snapshot } = useSnapshot();
  const halted = snapshot?.halted ?? false;
  const controls = snapshot?.controls ?? { paused: false, killed: false, stop_requested: false };

  useEffect(() => {
    let raf: number;
    const canvas = sparkRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d')!;
    const dpr = window.devicePixelRatio || 1;
    const width = canvas.clientWidth;
    const height = canvas.clientHeight;
    canvas.width = width * dpr;
    canvas.height = height * dpr;
    ctx.scale(dpr, dpr);
    let phase = 0;
    const data: number[] = Array(64).fill(0.5);
    function draw() {
      phase += 0.1;
      data.push(Math.sin(phase) * 0.3 + Math.random() * 0.4);
      data.shift();
      ctx.clearRect(0, 0, width, height);
      ctx.beginPath();
      ctx.strokeStyle = '#06B6D4';
      ctx.lineWidth = 1.5;
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      for (let i = 0; i < data.length; i++) {
        const x = (i / (data.length - 1)) * width;
        const y = height - data[i] * height - 4;
        if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
      raf = requestAnimationFrame(draw);
    }
    draw();
    return () => cancelAnimationFrame(raf);
  }, []);

  const statusColor = halted || controls.killed ? 'text-obsidian-copper' : 'text-obsidian-cyan';
  const statusText = halted ? 'HALTED' : controls.killed ? 'KILLED' : controls.paused ? 'PAUSED' : 'ONLINE';

  return (
    <div className="flex h-screen w-screen overflow-hidden text-obsidian-white selection:bg-obsidian-cyan selection:text-obsidian-surface">
      <nav className={`relative z-10 flex-col w-14 md:w-52 shrink-0 border-r border-obsidian-border bg-obsidian-surface/95 backdrop-blur transition-all duration-300 ${collapsed ? 'w-14' : 'w-52'}`}>
        <div className="flex items-center justify-between h-14 px-3 border-b border-obsidian-border">
          <div className="flex items-center gap-2">
            <div className={`w-2 h-2 rounded-full ${halted || controls.killed ? 'bg-obsidian-copper' : 'bg-obsidian-cyan'} animate-pulse`} />
            <span className={`font-sora text-xs font-bold tracking-wider ${collapsed ? 'hidden' : 'inline-block'} uppercase`}>rust core</span>
          </div>
          <button
            onClick={() => setCollapsed(!collapsed)}
            className="p-2 hover:bg-obsidian-border rounded transition"
            title="Collapse navigation"
          >
            <Settings size={20} />
          </button>
        </div>
        <div className="flex-1 overflow-y-auto p-2 space-y-1">
          {NAV.map((item) => {
            const Icon = item.icon;
            const active = location.pathname === item.path;
            return (
              <a
                key={item.path}
                href={item.path}
                className={`flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-sora transition ${active ? 'bg-obsidian-container border border-obsidian-border text-obsidian-white' : 'text-obsidian-white/70 hover:bg-obsidian-border/50 hover:text-obsidian-white'}`}
              >
                <Icon size={18} className={active ? 'text-obsidian-cyan' : ''} />
                {collapsed ? null : <span>{item.label}</span>}
              </a>
            );
          })}
        </div>
        <div className="p-3 border-t border-obsidian-border space-y-2">
          <div className={`flex items-center justify-between px-2 py-2 rounded bg-obsidian-surface border border-obsidian-border/50`}>
            <span className="text-[10px] font-bold tracking-wider text-obsidian-white/50 uppercase">Status</span>
            <span className={`text-[10px] mono font-bold ${statusColor}`}>{statusText}</span>
          </div>
          <canvas ref={sparkRef} className="w-full h-8 mt-1 opacity-60" />
        </div>
      </nav>
      <main className="flex-1 flex flex-col overflow-hidden relative bg-obsidian-surface">
        <header className="h-16 border-b border-obsidian-border bg-obsidian-surface/90 backdrop-blur flex items-center justify-between px-6 z-10 header-pulse">
          <div className="flex items-center gap-3">
            <div className="w-6 h-6 rounded-md bg-obsidian-container border border-obsidian-border flex items-center justify-center">
              <HardDrive size={16} className="text-obsidian-cyan" />
            </div>
            <h1 className="font-sora text-sm font-bold tracking-wider uppercase">RUST QUANTITATIVE TRADING ENGINE</h1>
          </div>
          <div className="flex items-center gap-3">
            <div className="hidden md:flex flex-col items-end gap-1">
              <span className="text-[11px] text-obsidian-white/50 uppercase tracking-wider">SYMBOL PAIR</span>
              <select className="bg-transparent border-none text-xs font-mono text-obsidian-white outline-none appearance-none cursor-pointer">
                <option>BTC/USDT</option>
                <option>ETH/USDT</option>
                <option>SOL/USDT</option>
              </select>
            </div>
            <button className="flex items-center gap-2 px-3 py-1.5 rounded bg-obsidian-copper text-obsidian-surface text-xs font-bold hover:bg-obsidian-white/90 transition opacity-70 cursor-not-allowed">
              <Play size={14} /> Launch Terminal
            </button>
          </div>
        </header>
        <div className="flex-1 overflow-auto p-4 md:p-6">
          {children}
        </div>
      </main>
    </div>
  );
}
