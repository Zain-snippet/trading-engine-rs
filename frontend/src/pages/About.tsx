import { Link } from 'react-router-dom';
import {
  ArrowRight,
  BookOpen,
  BrainCircuit,
  FileCheck2,
  Github,
  Lock,
  ScrollText,
  ShieldCheck,
  Workflow,
} from 'lucide-react';
import Reveal from '@/components/ui/Reveal';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';

const GITHUB_URL = 'https://github.com/Zain-snippet/trading-engine-rs';

const CRATES = [
  { name: 'core', body: 'Domain types, time utilities and the deterministic strategy primitives.' },
  { name: 'binance', body: 'Spot testnet client: REST signing, order models and decimal handling.' },
  { name: 'persistence', body: 'Snapshot-compatible state store plus the append-only trade journal.' },
  { name: 'live', body: 'Execution loop, manual orders, protective exits and reconciliation.' },
  { name: 'control', body: 'Pause/resume/stop/kill marker primitives shared by CLI and HTTP.' },
  { name: 'server', body: 'Axum API, WebSocket snapshots, OAuth sessions and static UI hosting.' },
  { name: 'cli', body: 'Single operator binary: run, serve, control and inspect.' },
];

const PRINCIPLES = [
  {
    icon: FileCheck2,
    title: 'Honest by construction',
    body: 'Unconfigured execution returns 503. Unconfigured providers are labelled. Protective modes are derived from real state, not assumed.',
  },
  {
    icon: BrainCircuit,
    title: 'No black boxes',
    body: 'Rules over learned weights. You can read the strategy, replay decisions and explain every entry and exit.',
  },
  {
    icon: Lock,
    title: 'Small trust surface',
    body: 'Loopback by default, explicit CORS allow-list, separated UI identity and command authorization, no wildcard origins.',
  },
  {
    icon: ScrollText,
    title: 'Recoverable state',
    body: 'Every mutation lands in persisted orders and a journal, so a restart can reconcile instead of guessing.',
  },
];

export default function About() {
  useDocumentTitle('About');

  return (
    <div className="mx-auto max-w-5xl px-4 py-12 sm:px-6 lg:px-8">
      <Reveal>
        <p className="text-[11px] font-semibold uppercase tracking-[0.2em] text-obsidian-cyan">About</p>
        <h1 className="mt-2 max-w-3xl text-3xl font-bold leading-tight tracking-tight sm:text-4xl">
          Built to be read, not just run.
        </h1>
        <p className="mt-4 max-w-2xl text-sm leading-relaxed text-obsidian-white/65">
          Most trading bots hide their decision path behind a model or an opaque framework. This one is a
          Rust workspace where the strategy, the risk gate and the persistence layer are ordinary,
          inspectable code — and the dashboard is designed to tell you when it cannot do something.
        </p>
      </Reveal>

      <div className="mt-10 grid gap-4 sm:grid-cols-2">
        {PRINCIPLES.map((principle, index) => (
          <Reveal key={principle.title} delay={index * 70}>
            <div className="bento-card h-full p-5">
              <div className="flex h-9 w-9 items-center justify-center rounded-md border border-obsidian-border bg-obsidian-surface text-obsidian-copper">
                <principle.icon size={16} />
              </div>
              <h2 className="mt-3 text-sm font-bold">{principle.title}</h2>
              <p className="mt-1.5 text-xs leading-relaxed text-obsidian-white/65">{principle.body}</p>
            </div>
          </Reveal>
        ))}
      </div>

      <Reveal>
        <div className="mt-10 flex items-center gap-2">
          <Workflow size={16} className="text-obsidian-cyan" />
          <h2 className="text-lg font-bold tracking-tight">The workspace</h2>
        </div>
        <div className="mt-3 overflow-hidden rounded-lg border border-obsidian-border">
          {CRATES.map((crate, index) => (
            <div
              key={crate.name}
              className={`flex flex-col gap-1 px-4 py-3 sm:flex-row sm:items-baseline sm:gap-4 ${
                index > 0 ? 'border-t border-obsidian-border/60' : ''
              }`}
            >
              <code className="w-24 shrink-0 text-xs font-bold text-obsidian-cyan">{crate.name}</code>
              <span className="text-[11px] leading-relaxed text-obsidian-white/65">{crate.body}</span>
            </div>
          ))}
        </div>
      </Reveal>

      <Reveal>
        <div className="mt-10 grid gap-4 sm:grid-cols-2">
          <div className="bento-card p-5">
            <div className="flex items-center gap-2 text-sm font-bold">
              <ShieldCheck size={15} className="text-obsidian-cyan" /> What it will not do
            </div>
            <ul className="mt-2 space-y-1.5 text-[11px] leading-relaxed text-obsidian-white/65">
              <li>· Fabricate an order acknowledgement when no engine is hosted.</li>
              <li>· Claim an OAuth provider works before credentials exist.</li>
              <li>· Show a Sharpe ratio it never computed.</li>
              <li>· Trade mainnet by default.</li>
            </ul>
          </div>
          <div className="bento-card p-5">
            <div className="flex items-center gap-2 text-sm font-bold">
              <BookOpen size={15} className="text-obsidian-copper" /> Stack
            </div>
            <div className="mt-2 flex flex-wrap gap-1.5">
              {['Rust 2021', 'tokio', 'axum', 'serde', 'reqwest', 'React 18', 'TypeScript', 'Vite', 'Tailwind CSS', 'lucide'].map(
                (item) => (
                  <span
                    key={item}
                    className="rounded border border-obsidian-border bg-obsidian-surface/60 px-2 py-0.5 font-mono text-[10px] text-obsidian-white/65"
                  >
                    {item}
                  </span>
                ),
              )}
            </div>
          </div>
        </div>
      </Reveal>

      <Reveal>
        <div className="mt-10 flex flex-wrap items-center gap-3 rounded-xl border border-obsidian-border bg-obsidian-container p-6">
          <div className="flex-1">
            <h2 className="text-sm font-bold">Read the code, then run the engine.</h2>
            <p className="mt-1 text-[11px] text-obsidian-white/65">
              The repository includes the tests that pin the API's honest failure modes.
            </p>
          </div>
          <a
            href={GITHUB_URL}
            target="_blank"
            rel="noreferrer"
            className="btn-secondary"
          >
            <Github size={14} /> Source
          </a>
          <Link to="/docs" className="btn-primary">
            Documentation <ArrowRight size={13} />
          </Link>
        </div>
      </Reveal>
    </div>
  );
}
