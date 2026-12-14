import { Navigate, useNavigate, useSearchParams } from 'react-router-dom';
import { AlertTriangle, ArrowLeft, ArrowRight, LogIn, ShieldCheck } from 'lucide-react';
import { useAuth } from '@/context/auth';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import ThemeToggle from '@/components/ThemeToggle';
import Brand from '@/components/Brand';

function GoogleIcon() {
  return (
    <svg viewBox="0 0 48 48" width="18" height="18" aria-hidden="true">
      <path
        fill="#EA4335"
        d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
      />
      <path
        fill="#4285F4"
        d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
      />
      <path
        fill="#FBBC05"
        d="M10.53 28.59a14.5 14.5 0 0 1 0-9.18l-7.98-6.19a24.01 24.01 0 0 0 0 21.56l7.98-6.19z"
      />
      <path
        fill="#34A853"
        d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
      />
    </svg>
  );
}

function BinanceIcon() {
  return (
    <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">
      <path fill="#F3BA2F" d="M12 2.5 14.9 5.4 12 8.3 9.1 5.4 12 2.5z" />
      <path fill="#F3BA2F" d="M5.4 9.1 8.3 12l-2.9 2.9L2.5 12l2.9-2.9z" />
      <path fill="#F3BA2F" d="M18.6 9.1 21.5 12l-2.9 2.9L15.7 12l2.9-2.9z" />
      <path fill="#F3BA2F" d="M12 15.7 14.9 18.6 12 21.5 9.1 18.6 12 15.7z" />
      <path fill="#F3BA2F" d="m12 8.9 3.1 3.1L12 15.1 8.9 12 12 8.9z" />
    </svg>
  );
}

export default function Login() {
  useDocumentTitle('Sign in');
  const { user, providers, authRequired, loading, login } = useAuth();
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const error = searchParams.get('error');

  if (user) {
    return <Navigate to="/dashboard" replace />;
  }

  return (
    <div className="flex min-h-screen flex-col bg-obsidian-black font-sans text-obsidian-white">
      <header className="flex items-center justify-between px-4 py-4 sm:px-6">
        <div className="flex items-center gap-3">
          <ThemeToggle />
          <Brand />
        </div>
        <span className="hidden items-center gap-1.5 font-mono text-[11px] text-obsidian-white/50 sm:flex">
          <ShieldCheck size={12} /> loopback · spot_testnet
        </span>
      </header>

      <main className="flex-1 flex items-center justify-center px-4 py-8">
        <div className="bento-card w-full max-w-md !p-6 sm:!p-8">
          <div className="flex items-center gap-3 mb-1">
            <div className="w-10 h-10 rounded-lg bg-obsidian-copper/15 border border-obsidian-copper/40 flex items-center justify-center text-obsidian-copper">
              <LogIn size={18} />
            </div>
            <div>
              <h1 className="text-xl font-semibold tracking-tight">Sign in</h1>
              <p className="text-xs text-obsidian-white/50">
                {authRequired
                  ? 'Authentication is required to open the trading dashboard.'
                  : 'OAuth is not configured — you can continue in local operator mode.'}
              </p>
            </div>
          </div>

          {error && (
            <div className="mt-4 flex items-start gap-2 rounded-md border border-red-500/50 bg-red-500/10 px-3 py-2 text-xs text-red-300">
              <AlertTriangle size={14} className="mt-0.5 shrink-0" />
              <span className="break-words">Sign-in failed: {error}</span>
            </div>
          )}

          <div className="mt-6 space-y-3">
            {providers.map((provider) => (
              <button
                key={provider.id}
                type="button"
                disabled={!provider.configured}
                onClick={() => login(provider.id)}
                className="group flex w-full items-center justify-between gap-3 rounded-md border border-obsidian-border bg-obsidian-surface px-4 py-3 text-sm transition-colors duration-200 enabled:hover:border-obsidian-copper/70 enabled:hover:bg-obsidian-container disabled:cursor-not-allowed disabled:opacity-55"
              >
                <span className="flex items-center gap-3">
                  <span className="flex h-7 w-7 items-center justify-center rounded bg-white/5">
                    {provider.id === 'google' ? <GoogleIcon /> : <BinanceIcon />}
                  </span>
                  <span className="font-medium">Continue with {provider.label}</span>
                </span>
                {provider.configured ? (
                  <ArrowRight
                    size={15}
                    className="text-obsidian-white/40 transition-transform duration-200 group-hover:translate-x-0.5 group-hover:text-obsidian-copper"
                  />
                ) : (
                  <span className="rounded-full border border-obsidian-border px-2 py-0.5 text-[10px] uppercase tracking-wide text-obsidian-white/40">
                    not configured
                  </span>
                )}
              </button>
            ))}

            {!loading && providers.length === 0 && (
              <p className="rounded-md border border-obsidian-border bg-obsidian-surface px-3 py-2 text-xs text-obsidian-white/50">
                Could not load sign-in providers. The dashboard is still reachable in local
                mode.
              </p>
            )}
          </div>

          {!authRequired && (
            <button
              type="button"
              onClick={() => navigate('/dashboard')}
              className="mt-4 flex w-full items-center justify-center gap-2 rounded-md bg-obsidian-copper px-4 py-2.5 text-sm font-semibold text-obsidian-black transition-transform duration-200 hover:scale-[1.01]"
            >
              Continue in local mode <ArrowRight size={15} />
            </button>
          )}

          <p className="mt-6 text-[11px] leading-relaxed text-obsidian-white/40">
            Sign-in is an identity gate for this dashboard only. Trading commands still require
            the engine bearer token configured on the server.
          </p>

          <button
            type="button"
            onClick={() => navigate('/')}
            className="mt-4 flex items-center gap-1.5 text-[11px] text-obsidian-white/45 transition-colors hover:text-obsidian-copper"
          >
            <ArrowLeft size={12} /> Back to home
          </button>
        </div>
      </main>
    </div>
  );
}
