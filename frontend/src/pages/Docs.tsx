import { useState, type ReactNode } from 'react';
import { Check, Copy, ExternalLink } from 'lucide-react';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { cn } from '@/lib/cn';

const GITHUB_URL = 'https://github.com/Zain-snippet/trading-engine-rs';

const SECTIONS = [
  { id: 'quickstart', label: 'Quickstart' },
  { id: 'configuration', label: 'Configuration' },
  { id: 'authentication', label: 'Authentication' },
  { id: 'api', label: 'API reference' },
  { id: 'deployment', label: 'Deployment' },
  { id: 'operations', label: 'Operations' },
];

const ENV_VARS: { name: string; default: string; notes: string }[] = [
  { name: 'SERVER_HOST', default: '127.0.0.1', notes: 'Bind address. Loopback keeps the API off the LAN.' },
  { name: 'SERVER_PORT / PORT', default: '8080', notes: 'Listen port; --port wins over both.' },
  { name: 'STATE_DIR', default: 'state', notes: 'Persisted bot state, journal and API token file.' },
  { name: 'LOG_DIR', default: 'logs', notes: 'Engine and server log directory.' },
  { name: 'ENGINE_API_TOKEN', default: 'generated', notes: 'Bearer token required by every mutating route.' },
  { name: 'ALLOWED_ORIGINS', default: 'Vite dev origins', notes: 'Comma-separated CORS allow-list; never uses *.' },
  { name: 'FRONTEND_DIST', default: 'frontend/dist', notes: 'Built UI directory served with SPA fallback.' },
  { name: 'FRONTEND_BASE_URL', default: 'server origin', notes: 'Public URL used for post-login redirects.' },
  { name: 'OAUTH_REDIRECT_BASE', default: 'server origin', notes: 'Base URL the provider calls back to.' },
  { name: 'GOOGLE_OAUTH_CLIENT_ID', default: 'unset', notes: 'Enables Google sign-in when set.' },
  { name: 'GOOGLE_OAUTH_CLIENT_SECRET', default: 'unset', notes: 'Google token exchange secret.' },
  { name: 'BINANCE_OAUTH_CLIENT_ID', default: 'unset', notes: 'Enables Binance sign-in (PKCE) when set.' },
  { name: 'BINANCE_OAUTH_CLIENT_SECRET', default: 'unset', notes: 'Binance token exchange secret.' },
  { name: 'BINANCE_OAUTH_USERINFO_URL', default: 'unset', notes: 'Partnership-specific userinfo endpoint.' },
  { name: 'BINANCE_TESTNET_API_KEY', default: 'unset', notes: 'Required only by the hosted live engine.' },
  { name: 'BINANCE_TESTNET_API_SECRET', default: 'unset', notes: 'Required only by the hosted live engine.' },
];

const ENDPOINTS: { method: string; path: string; auth: string; notes: string }[] = [
  { method: 'GET', path: '/api/health', auth: 'public', notes: 'Version, lifecycle and protection posture.' },
  { method: 'GET', path: '/api/snapshot & /snapshot.json', auth: 'public', notes: 'Schema v1 monitoring snapshot.' },
  { method: 'GET', path: '/ws', auth: 'public', notes: 'Snapshot stream with polling fallback.' },
  { method: 'GET', path: '/api/auth/providers', auth: 'public', notes: 'Configured providers and whether login is required.' },
  { method: 'GET', path: '/api/auth/:provider/start', auth: 'public', notes: 'Begins the OAuth2 authorization-code flow.' },
  { method: 'GET', path: '/api/auth/:provider/callback', auth: 'public', notes: 'Exchanges the code, redirects with a session token.' },
  { method: 'GET', path: '/api/auth/me', auth: 'session', notes: 'Resolves the session bearer token to a profile.' },
  { method: 'POST', path: '/api/auth/logout', auth: 'session', notes: 'Revokes the current session token.' },
  { method: 'GET', path: '/api/settings', auth: 'session or local', notes: 'Per-identity dashboard preferences.' },
  { method: 'PUT', path: '/api/settings', auth: 'session or local', notes: 'Partial update of those preferences.' },
  { method: 'POST', path: '/api/orders', auth: 'bearer', notes: 'Market order through the hosted engine; 503 if none.' },
  { method: 'DELETE', path: '/api/orders/:id', auth: 'bearer', notes: 'Cancel through the hosted engine.' },
  { method: 'POST', path: '/api/control/pause|resume|start|stop|kill', auth: 'bearer', notes: 'Same primitives as the CLI.' },
];

function CodeBlock({ code, label }: { code: string; label?: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="group relative overflow-hidden rounded-md border border-obsidian-border bg-obsidian-surface">
      {label && (
        <div className="border-b border-obsidian-border/70 px-3 py-1.5 text-[10px] font-semibold uppercase tracking-[0.16em] text-obsidian-white/40">
          {label}
        </div>
      )}
      <pre className="overflow-x-auto p-3 text-[11.5px] leading-relaxed text-obsidian-white/75">
        <code>{code}</code>
      </pre>
      <button
        type="button"
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(code);
            setCopied(true);
            setTimeout(() => setCopied(false), 1600);
          } catch {
            // Clipboard unavailable; code remains selectable.
          }
        }}
        aria-label="Copy code"
        className="absolute right-2 top-2 rounded border border-obsidian-border bg-obsidian-container/90 p-1 text-obsidian-white/50 opacity-0 transition-opacity hover:text-obsidian-copper group-hover:opacity-100"
      >
        {copied ? <Check size={12} /> : <Copy size={12} />}
      </button>
    </div>
  );
}

function Section({
  id,
  title,
  children,
  lead,
}: {
  id: string;
  title: string;
  lead?: string;
  children: ReactNode;
}) {
  return (
    <section id={id} className="scroll-mt-24">
      <h2 className="text-lg font-bold tracking-tight">{title}</h2>
      {lead && <p className="mt-1 text-xs leading-relaxed text-obsidian-white/50">{lead}</p>}
      <div className="mt-3 space-y-3 text-xs leading-relaxed text-obsidian-white/65">{children}</div>
    </section>
  );
}

function Table({ head, rows }: { head: string[]; rows: ReactNode[][] }) {
  return (
    <div className="overflow-x-auto rounded-md border border-obsidian-border">
      <table className="w-full min-w-[560px] text-left text-[11px]">
        <thead className="bg-obsidian-surface/60">
          <tr>
            {head.map((cell) => (
              <th
                key={cell}
                className="px-3 py-2 text-[9px] font-semibold uppercase tracking-[0.14em] text-obsidian-white/40"
              >
                {cell}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, index) => (
            <tr key={index} className="border-t border-obsidian-border/50">
              {row.map((cell, cellIndex) => (
                <td key={cellIndex} className="px-3 py-1.5 align-top">
                  {cell}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export default function Docs() {
  useDocumentTitle('Documentation');

  return (
    <div className="mx-auto max-w-6xl px-4 py-10 sm:px-6 lg:px-8">
      <div className="mb-8">
        <p className="text-[11px] font-semibold uppercase tracking-[0.2em] text-obsidian-copper">
          Documentation
        </p>
        <h1 className="mt-1 text-3xl font-bold tracking-tight">Run, observe and deploy the engine</h1>
        <p className="mt-2 max-w-2xl text-xs leading-relaxed text-obsidian-white/50">
          Everything here describes the code in this repository — no aspirational features. If a
          capability needs configuration, it says so and the API answers honestly until it is set.
        </p>
      </div>

      <div className="grid grid-cols-1 gap-8 lg:grid-cols-[200px_1fr]">
        <aside className="hidden lg:block">
          <nav className="sticky top-24 space-y-1 border-l border-obsidian-border pl-3" aria-label="On this page">
            {SECTIONS.map((section) => (
              <a
                key={section.id}
                href={`#${section.id}`}
                className="block rounded px-2 py-1 text-[11px] text-obsidian-white/45 transition-colors hover:bg-obsidian-border/40 hover:text-obsidian-white"
              >
                {section.label}
              </a>
            ))}
            <a
              href={GITHUB_URL}
              target="_blank"
              rel="noreferrer"
              className="mt-2 flex items-center gap-1 rounded px-2 py-1 text-[11px] text-obsidian-cyan hover:underline"
            >
              Source <ExternalLink size={10} />
            </a>
          </nav>
        </aside>

        <div className="space-y-10">
          <Section
            id="quickstart"
            title="Quickstart"
            lead="Two paths: a Vite dev loop, or a single-origin build that the Rust server hosts."
          >
            <CodeBlock
              label="development"
              code={`# terminal 1 — API server (monitoring + control)
cargo run -p trading-engine-cli -- serve config.toml --host 127.0.0.1 --port 8080

# terminal 2 — UI with the dev proxy
cd frontend && npm ci && npm run dev   # http://127.0.0.1:5173`}
            />
            <CodeBlock
              label="single origin (production shape)"
              code={`cd frontend && npm ci && npm run build && cd ..
cargo run --release -p trading-engine-cli -- serve config.toml --port 8080
# http://127.0.0.1:8080/ serves the built UI with history fallback`}
            />
            <p>
              The server logs whether static hosting is enabled. Deep links such as{' '}
              <code className="text-obsidian-white/80">/settings</code> return the SPA shell, while unknown{' '}
              <code className="text-obsidian-white/80">/api/*</code> paths stay JSON 404s.
            </p>
          </Section>

          <Section
            id="configuration"
            title="Configuration"
            lead="Environment variables are resolved at startup; CLI flags win for host and port."
          >
            <Table
              head={['Variable', 'Default', 'Purpose']}
              rows={ENV_VARS.map((row) => [
                <code className="text-obsidian-white/80">{row.name}</code>,
                <span className="font-mono text-[10px] text-obsidian-white/45">{row.default}</span>,
                row.notes,
              ])}
            />
            <p className="rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 px-3 py-2 text-[11px] text-obsidian-white/45">
              A generated <code>ENGINE_API_TOKEN</code> is written to{' '}
              <code>&lt;STATE_DIR&gt;/.engine-api-token</code> so the dev proxy can pick it up without
              copying secrets by hand.
            </p>
          </Section>

          <Section
            id="authentication"
            title="Authentication"
            lead="Two independent layers: UI identity and command authorization."
          >
            <div className="grid gap-3 sm:grid-cols-2">
              <div className="rounded-md border border-obsidian-border bg-obsidian-surface/40 p-3">
                <h3 className="text-xs font-bold text-obsidian-cyan">Dashboard session (OAuth2)</h3>
                <p className="mt-1 text-[11px] text-obsidian-white/50">
                  Google and Binance authorization-code flows issue an in-memory session token. It gates
                  the UI and authorizes settings, nothing else.
                </p>
              </div>
              <div className="rounded-md border border-obsidian-border bg-obsidian-surface/40 p-3">
                <h3 className="text-xs font-bold text-obsidian-copper">Command bearer token</h3>
                <p className="mt-1 text-[11px] text-obsidian-white/50">
                  Every order and control route requires{' '}
                  <code>Authorization: Bearer &lt;ENGINE_API_TOKEN&gt;</code>, even for a signed-in user.
                </p>
              </div>
            </div>
            <CodeBlock
              label="google + binance"
              code={`$env:GOOGLE_OAUTH_CLIENT_ID = "<client-id>"
$env:GOOGLE_OAUTH_CLIENT_SECRET = "<client-secret>"
$env:BINANCE_OAUTH_CLIENT_ID = "<client-id>"
$env:BINANCE_OAUTH_CLIENT_SECRET = "<client-secret>"

# register these redirect URIs with the providers
#   http://127.0.0.1:8080/api/auth/google/callback
#   http://127.0.0.1:8080/api/auth/binance/callback`}
            />
            <p>
              With no provider configured the dashboard shows each one as “not configured” and runs in
              local operator mode. It never fakes a sign-in. Sessions live in memory, so a server restart
              signs everyone out.
            </p>
          </Section>

          <Section
            id="api"
            title="API reference"
            lead="All routes return JSON except the SPA fallback. Command routes never report success for an order that did not execute."
          >
            <Table
              head={['Method', 'Path', 'Auth', 'Notes']}
              rows={ENDPOINTS.map((row) => [
                <span className={cn('font-mono text-[10px] font-bold', row.method === 'GET' ? 'text-obsidian-cyan' : 'text-obsidian-copper')}>
                  {row.method}
                </span>,
                <code className="text-obsidian-white/80">{row.path}</code>,
                <span className="text-[10px] text-obsidian-white/45">{row.auth}</span>,
                row.notes,
              ])}
            />
            <CodeBlock
              label="examples"
              code={`curl http://127.0.0.1:8080/api/health
curl http://127.0.0.1:8080/api/settings

# control (requires the bearer token)
curl -X POST -H "Authorization: Bearer $env:ENGINE_API_TOKEN" \\
  http://127.0.0.1:8080/api/control/pause`}
            />
          </Section>

          <Section
            id="deployment"
            title="Deployment"
            lead="One Rust binary can serve the API, the WebSocket stream and the built UI."
          >
            <CodeBlock
              label="docker"
              code={`docker build -t trading-engine .
docker run --rm -p 8080:8080 \\
  -v "$PWD/state:/app/state" \\
  -e ENGINE_API_TOKEN="$(openssl rand -hex 32)" \\
  trading-engine`}
            />
            <ul className="list-disc space-y-1 pl-5">
              <li>
                Use <code>FRONTEND_DIST=/app/frontend/dist</code> (the image already does) so the server
                hosts the SPA.
              </li>
              <li>
                Put TLS in front with a reverse proxy. If you want the dashboard's buttons to work behind
                that proxy, inject the bearer token there (or use the Vite dev proxy locally) — the browser
                knowingly does not hold the command token.
              </li>
              <li>
                Set <code>FRONTEND_BASE_URL</code> and <code>OAUTH_REDIRECT_BASE</code> to the public origin
                when running behind a proxy.
              </li>
              <li>
                Keep <code>STATE_DIR</code> on a persistent volume: positions, the journal, UI settings and
                the generated token live there.
              </li>
            </ul>
          </Section>

          <Section
            id="operations"
            title="Operations"
            lead="What the badges mean, and how to recover."
          >
            <ul className="list-disc space-y-1 pl-5">
              <li>
                <strong>Protective mode</strong> is derived, not configured. “No open positions” is the
                honest state when there is nothing to protect; “unattended · unsafe” means positions exist
                but no engine process is polling prices.
              </li>
              <li>
                <strong>Lifecycle</strong> comes from persisted controls: running, paused, stopping, halted
                or killed.
              </li>
              <li>
                <strong>Stream badge</strong> shows live when the WebSocket is open, polling when it falls
                back to HTTP, and offline when the last fetch failed.
              </li>
              <li>
                <strong>Discrepancies</strong> mean local state and exchange state disagree. Resolve them
                before resuming; the engine refuses to resume until reconciliation is clean.
              </li>
            </ul>
          </Section>
        </div>
      </div>
    </div>
  );
}
