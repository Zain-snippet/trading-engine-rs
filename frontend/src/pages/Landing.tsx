import { useState } from 'react';
import { Link } from 'react-router-dom';
import {
  Activity,
  ArrowRight,
  BookOpen,
  Check,
  ChevronDown,
  Copy,
  FileJson2,
  GitBranch,
  Layers,
  Lock,
  Radio,
  ShieldCheck,
  Sparkles,
  Terminal,
} from 'lucide-react';
import Reveal from '@/components/ui/Reveal';
import StatusDot from '@/components/ui/StatusDot';
import { toneForLifecycle } from '@/components/ui/status';
import AnimatedNumber from '@/components/ui/AnimatedNumber';
import { useSnapshot } from '@/hooks/useSnapshot';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { useAuth } from '@/context/auth';
import { cn } from '@/lib/cn';

const FEATURES = [
  {
    icon: ShieldCheck,
    title: 'Pre-trade risk gate',
    body: 'Every order is validated against position limits, risk-per-trade and daily loss caps before it can reach the exchange.',
  },
  {
    icon: GitBranch,
    title: 'Deterministic rule engine',
    body: 'Signals come from explicit, auditable rules — no machine-learning model and no hidden inference step.',
  },
  {
    icon: FileJson2,
    title: 'Atomic state journal',
    body: 'Positions, orders and closed trades live in a persisted snapshot plus an append-only journal, so restarts are recoverable.',
  },
  {
    icon: Activity,
    title: 'Honest protective modes',
    body: 'The UI reports the posture the engine actually has — exchange-native, process-polled, or nothing to protect.',
  },
  {
    icon: Radio,
    title: 'Live dashboard',
    body: 'A WebSocket snapshot stream with HTTP polling fallback feeds the dashboard, terminal and portfolio views.',
  },
  {
    icon: Lock,
    title: 'Separated trust boundaries',
    body: 'OAuth is an identity gate for the UI only. Trading commands still require the server-side bearer token.',
  },
];

const STEPS = [
  {
    title: 'Configure',
    body: 'Point the engine at a spot-testnet API key and a config file. Nothing runs with mainnet funds by default.',
    icon: Layers,
  },
  {
    title: 'Run',
    body: 'Start the hosted engine or a monitoring-only API server; both speak the same snapshot and control protocol.',
    icon: Terminal,
  },
  {
    title: 'Observe & control',
    body: 'Watch positions, fills, discrepancies and protection posture. Pause, resume, stop or kill through real primitives.',
    icon: Activity,
  },
];

const FAQ = [
  {
    q: 'Is this a live-money trading bot?',
    a: 'The engine is built for the Binance spot testnet. Order routes refuse to fabricate fills: with no hosted engine they answer 503, and with an engine they execute through the same primitives the CLI uses.',
  },
  {
    q: 'Does it use machine learning?',
    a: 'No. The strategy and risk layers are deterministic rules over market data. The decision path is reproducible and auditable.',
  },
  {
    q: 'What does the dashboard need to run?',
    a: 'Only the Rust API server. It serves the built frontend, the snapshot feed and the control routes from one origin. For development, Vite proxies to it.',
  },
  {
    q: 'How does sign-in work?',
    a: 'Google and Binance OAuth2 are supported and are optional. A provider is shown as “not configured” until its client id and secret are set; with none configured the dashboard runs in local operator mode.',
  },
  {
    q: 'Can I host it?',
    a: 'Yes. Build the frontend, point the server at the dist directory, and run the binary behind a reverse proxy. Docker is documented in the repository.',
  },
];

const QUICKSTART = `# 1. build the UI once
cd frontend && npm ci && npm run build && cd ..

# 2. start the API + dashboard on one origin
cargo run -p trading-engine-cli -- serve config.toml --port 8080

# 3. open http://127.0.0.1:8080`;

function LiveCard() {
  const { snapshot, loading, error } = useSnapshot();
  const lifecycle = snapshot?.server?.lifecycle ?? 'unknown';
  const tone = toneForLifecycle(lifecycle);
  const controls = snapshot?.controls;
  const positions = snapshot?.positions?.length ?? 0;
  const pnl = snapshot?.closed_trades?.realized_pnl ?? 0;
  const updated = snapshot?.generated_at ? new Date(snapshot.generated_at) : null;

  return (
    <div className="bento-card relative overflow-hidden p-5">
      <div className="pointer-events-none absolute -right-16 -top-16 h-40 w-40 rounded-full bg-obsidian-cyan/10 blur-2xl" />
      <div className="flex items-center justify-between">
        <span className="text-[10px] font-semibold uppercase tracking-[0.18em] text-obsidian-white/65">
          Live engine
        </span>
        <span className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-obsidian-white/65">
          <StatusDot tone={error ? 'danger' : tone} pulse={!error} />
          {error ? 'offline' : loading ? 'connecting' : lifecycle}
        </span>
      </div>

      <div className="mt-4 grid grid-cols-2 gap-3 text-left">
        <div>
          <div className="text-[9px] uppercase tracking-[0.16em] text-obsidian-white/65">Environment</div>
          <div className="mono mt-1 text-sm font-semibold">{snapshot?.environment ?? '—'}</div>
        </div>
        <div>
          <div className="text-[9px] uppercase tracking-[0.16em] text-obsidian-white/65">Open positions</div>
          <div className="mono mt-1 text-sm font-semibold">{positions}</div>
        </div>
        <div>
          <div className="text-[9px] uppercase tracking-[0.16em] text-obsidian-white/65">Realized PnL</div>
          <AnimatedNumber
            value={pnl}
            prefix={pnl >= 0 ? '+$' : '−$'}
            decimals={2}
            className="mt-1 block text-sm font-semibold text-obsidian-cyan"
          />
        </div>
        <div>
          <div className="text-[9px] uppercase tracking-[0.16em] text-obsidian-white/65">Paused / killed</div>
          <div className="mono mt-1 text-sm font-semibold">
            {controls ? `${controls.paused ? 'yes' : 'no'} / ${controls.killed ? 'yes' : 'no'}` : '—'}
          </div>
        </div>
      </div>

      <div className="mt-4 flex items-center justify-between border-t border-obsidian-border/60 pt-3 text-[10px] text-obsidian-white/65">
        <span className="flex items-center gap-1.5">
          <FileJson2 size={11} /> schema v{snapshot?.schema_version ?? 1}
        </span>
        <span>{updated ? `updated ${updated.toLocaleTimeString()}` : 'waiting for first snapshot'}</span>
      </div>
    </div>
  );
}

function CopyBlock() {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(QUICKSTART);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard unavailable (non-secure context); the text is selectable.
    }
  };

  return (
    <div className="overflow-hidden rounded-lg border border-obsidian-border bg-obsidian-surface">
      <div className="flex items-center justify-between border-b border-obsidian-border/70 px-3 py-2">
        <span className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-[0.16em] text-obsidian-white/65">
          <Terminal size={12} /> quickstart
        </span>
        <button
          type="button"
          onClick={copy}
          className="flex items-center gap-1 rounded border border-obsidian-border px-2 py-1 text-[10px] font-semibold text-obsidian-white/65 transition-colors hover:border-obsidian-copper/60 hover:text-obsidian-copper"
        >
          {copied ? <Check size={11} /> : <Copy size={11} />}
          {copied ? 'copied' : 'copy'}
        </button>
      </div>
      <pre className="overflow-x-auto p-4 text-[11.5px] leading-relaxed text-obsidian-white/75">
        <code>{QUICKSTART}</code>
      </pre>
    </div>
  );
}

function Faq() {
  const [open, setOpen] = useState<number | null>(0);
  return (
    <div className="divide-y divide-obsidian-border/60 rounded-lg border border-obsidian-border bg-obsidian-container">
      {FAQ.map((item, index) => {
        const expanded = open === index;
        return (
          <div key={item.q}>
            <button
              type="button"
              onClick={() => setOpen(expanded ? null : index)}
              aria-expanded={expanded}
              className="flex w-full items-center justify-between gap-4 px-4 py-3.5 text-left transition-colors hover:bg-obsidian-surface/40"
            >
              <span className="text-sm font-semibold text-obsidian-white/85">{item.q}</span>
              <ChevronDown
                size={15}
                className={cn(
                  'shrink-0 text-obsidian-white/65 transition-transform duration-300',
                  expanded && 'rotate-180 text-obsidian-copper',
                )}
              />
            </button>
            <div
              className={cn(
                'grid overflow-hidden transition-all duration-300 ease-out',
                expanded ? 'grid-rows-[1fr] opacity-100' : 'grid-rows-[0fr] opacity-0',
              )}
            >
              <div className="min-h-0">
                <p className="px-4 pb-4 text-xs leading-relaxed text-obsidian-white/65">{item.a}</p>
              </div>
            </div>
          </div>
        );
      })}
    </div>
  );
}

export default function Landing() {
  useDocumentTitle('Home');
  const { user, authRequired } = useAuth();
  const dashboardTo = authRequired && !user ? '/login' : '/dashboard';

  return (
    <div>
      {/* Hero */}
      <section className="relative overflow-hidden border-b border-obsidian-border/60">
        <div className="aurora pointer-events-none absolute inset-0 animate-drift" />
        <div className="surface-grid pointer-events-none absolute inset-0 opacity-60" />
        <div className="relative mx-auto grid max-w-7xl gap-10 px-4 pb-16 pt-14 sm:px-6 lg:grid-cols-12 lg:gap-8 lg:px-8 lg:pb-24 lg:pt-20">
          <div className="lg:col-span-7">
            <Reveal>
              <span className="pill border-obsidian-cyan/40 text-obsidian-cyan">
                <Sparkles size={11} /> rule-based · testnet · Rust
              </span>
            </Reveal>
            <Reveal delay={80}>
              <h1 className="mt-5 text-4xl font-bold leading-[1.05] tracking-tight sm:text-5xl lg:text-6xl">
                A trading engine you can
                <span className="relative ml-2 inline-block">
                  <span className="relative z-10 bg-gradient-to-r from-obsidian-copper via-amber-300 to-obsidian-cyan bg-clip-text text-transparent">
                    actually audit
                  </span>
                  <span className="absolute inset-x-0 bottom-1 -z-0 h-2 rounded bg-obsidian-copper/15" />
                </span>
                .
              </h1>
            </Reveal>
            <Reveal delay={160}>
              <p className="mt-5 max-w-xl text-sm leading-relaxed text-obsidian-white/65 sm:text-base">
                Deterministic signals, a pre-trade risk gate and an append-only journal — wrapped in a
                live dashboard that tells you exactly what the engine is doing, including when it
                refuses to trade.
              </p>
            </Reveal>
            <Reveal delay={240}>
              <div className="mt-8 flex flex-wrap items-center gap-3">
                <Link
                  to={dashboardTo}
                  className="group inline-flex items-center gap-2 rounded-md bg-obsidian-copper px-5 py-2.5 text-sm font-bold text-obsidian-black transition-all duration-200 hover:shadow-glow-copper active:scale-[0.98]"
                >
                  Open the dashboard
                  <ArrowRight size={15} className="transition-transform group-hover:translate-x-0.5" />
                </Link>
                <Link
                  to="/docs"
                  className="inline-flex items-center gap-2 rounded-md border border-obsidian-border px-5 py-2.5 text-sm font-semibold text-obsidian-white/75 transition-colors hover:border-obsidian-cyan/50 hover:text-obsidian-white"
                >
                  <BookOpen size={15} /> Read the docs
                </Link>
              </div>
            </Reveal>
            <Reveal delay={320}>
              <div className="mt-8 flex flex-wrap items-center gap-x-5 gap-y-2 text-[11px] text-obsidian-white/65">
                {['No ML inference', 'Spot testnet only', 'Commands need a bearer token'].map((item) => (
                  <span key={item} className="flex items-center gap-1.5">
                    <Check size={12} className="text-obsidian-cyan" /> {item}
                  </span>
                ))}
              </div>
            </Reveal>
          </div>

          <div className="lg:col-span-5">
            <Reveal delay={200} className="lg:animate-float">
              <LiveCard />
            </Reveal>
            <Reveal delay={300}>
              <div className="mt-3 grid grid-cols-3 gap-2 text-center">
                {[
                  { label: 'workspace', value: 'Rust 2021' },
                  { label: 'transport', value: 'WS + HTTP' },
                  { label: 'state', value: 'JSON + CSV' },
                ].map((item) => (
                  <div
                    key={item.label}
                    className="rounded-md border border-obsidian-border/70 bg-obsidian-container/60 px-2 py-2"
                  >
                    <div className="text-[9px] uppercase tracking-[0.14em] text-obsidian-white/65">
                      {item.label}
                    </div>
                    <div className="mono mt-0.5 text-[11px] font-semibold text-obsidian-white/75">
                      {item.value}
                    </div>
                  </div>
                ))}
              </div>
            </Reveal>
          </div>
        </div>
      </section>

      {/* Features */}
      <section className="mx-auto max-w-7xl px-4 py-16 sm:px-6 lg:px-8 lg:py-20">
        <Reveal>
          <p className="text-[11px] font-semibold uppercase tracking-[0.2em] text-obsidian-copper">
            What is inside
          </p>
          <h2 className="mt-2 max-w-2xl text-2xl font-bold tracking-tight sm:text-3xl">
            Engineered for correctness first, speed second.
          </h2>
        </Reveal>
        <div className="mt-8 grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {FEATURES.map((feature, index) => (
            <Reveal key={feature.title} delay={index * 60}>
              <div className="bento-card bento-card-hover group h-full p-5">
                <div className="flex h-9 w-9 items-center justify-center rounded-md border border-obsidian-border bg-obsidian-surface text-obsidian-cyan transition-colors group-hover:border-obsidian-cyan/50">
                  <feature.icon size={16} />
                </div>
                <h3 className="mt-3 text-sm font-bold">{feature.title}</h3>
                <p className="mt-1.5 text-xs leading-relaxed text-obsidian-white/65">{feature.body}</p>
              </div>
            </Reveal>
          ))}
        </div>
      </section>

      {/* How it works + quickstart */}
      <section className="border-y border-obsidian-border/60 bg-obsidian-surface/30">
        <div className="mx-auto grid max-w-7xl gap-10 px-4 py-16 sm:px-6 lg:grid-cols-2 lg:px-8 lg:py-20">
          <div>
            <Reveal>
              <p className="text-[11px] font-semibold uppercase tracking-[0.2em] text-obsidian-cyan">
                How it works
              </p>
              <h2 className="mt-2 text-2xl font-bold tracking-tight sm:text-3xl">
                One binary, one origin, no hidden state.
              </h2>
            </Reveal>
            <div className="mt-8 space-y-4">
              {STEPS.map((step, index) => (
                <Reveal key={step.title} delay={index * 90}>
                  <div className="flex gap-4">
                    <div className="flex flex-col items-center">
                      <span className="flex h-8 w-8 items-center justify-center rounded-full border border-obsidian-border bg-obsidian-container text-xs font-bold text-obsidian-copper">
                        {index + 1}
                      </span>
                      {index < STEPS.length - 1 && (
                        <span className="mt-1 h-full w-px flex-1 bg-gradient-to-b from-obsidian-border to-transparent" />
                      )}
                    </div>
                    <div className="pb-2">
                      <h3 className="flex items-center gap-2 text-sm font-bold">
                        <step.icon size={14} className="text-obsidian-white/65" /> {step.title}
                      </h3>
                      <p className="mt-1 text-xs leading-relaxed text-obsidian-white/65">{step.body}</p>
                    </div>
                  </div>
                </Reveal>
              ))}
            </div>
          </div>
          <Reveal delay={120}>
            <CopyBlock />
            <p className="mt-3 text-[11px] leading-relaxed text-obsidian-white/65">
              The server detects <code className="text-obsidian-white/65">frontend/dist</code> and serves
              it with a history fallback, so deep links such as{' '}
              <code className="text-obsidian-white/65">/settings</code> work in production.
            </p>
          </Reveal>
        </div>
      </section>

      {/* FAQ */}
      <section className="mx-auto max-w-4xl px-4 py-16 sm:px-6 lg:px-8 lg:py-20">
        <Reveal>
          <h2 className="text-center text-2xl font-bold tracking-tight sm:text-3xl">
            Questions operators ask
          </h2>
        </Reveal>
        <Reveal delay={100} className="mt-8">
          <Faq />
        </Reveal>
      </section>

      {/* CTA */}
      <section className="mx-auto max-w-7xl px-4 pb-20 sm:px-6 lg:px-8">
        <Reveal>
          <div className="relative overflow-hidden rounded-xl border border-obsidian-border bg-gradient-to-br from-obsidian-container via-obsidian-surface to-obsidian-container p-8 text-center sm:p-12">
            <div className="pointer-events-none absolute inset-0 aurora opacity-70" />
            <div className="relative">
              <h2 className="text-2xl font-bold tracking-tight sm:text-3xl">
                See the engine's real posture in one screen.
              </h2>
              <p className="mx-auto mt-2 max-w-lg text-xs leading-relaxed text-obsidian-white/65">
                Positions, protective mode, stream health, risk limits and control actions — with honest
                empty states when nothing is configured.
              </p>
              <div className="mt-6 flex flex-wrap items-center justify-center gap-3">
                <Link
                  to={dashboardTo}
                  className="group inline-flex items-center gap-2 rounded-md bg-obsidian-copper px-5 py-2.5 text-sm font-bold text-obsidian-black transition-all hover:shadow-glow-copper"
                >
                  {authRequired && !user ? 'Sign in' : 'Launch dashboard'}
                  <ArrowRight size={15} className="transition-transform group-hover:translate-x-0.5" />
                </Link>
                <Link
                  to="/about"
                  className="inline-flex items-center gap-2 rounded-md border border-obsidian-border px-5 py-2.5 text-sm font-semibold text-obsidian-white/75 hover:border-obsidian-copper/50 hover:text-obsidian-white"
                >
                  Architecture
                </Link>
              </div>
            </div>
          </div>
        </Reveal>
      </section>
    </div>
  );
}
