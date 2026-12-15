import type { ReactNode } from 'react';
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import Terminal from './pages/Terminal';
import Telemetry from './pages/Telemetry';
import StrategyLab from './pages/StrategyLab';
import PortfolioLedger from './pages/PortfolioLedger';
import Dashboard from './pages/Dashboard';
import Landing from './pages/Landing';
import Docs from './pages/Docs';
import About from './pages/About';
import Settings from './pages/Settings';
import NotFound from './pages/NotFound';
import Login from './pages/Login';
import AuthCallback from './pages/AuthCallback';
import AppLayout from './components/Layout';
import PublicShell from './components/PublicShell';
import Toaster from './components/Toaster';
import CommandPalette from './components/CommandPalette';
import { ErrorBoundary } from './components/ErrorBoundary';
import ThemeProvider from './context/ThemeProvider';
import AuthProvider from './context/AuthProvider';
import PreferencesProvider from './context/PreferencesProvider';
import ToastProvider from './context/ToastProvider';
import { useAuth } from './context/auth';
import Brand from './components/Brand';

function LoadingScreen() {
  return (
    <div className="flex min-h-screen items-center justify-center bg-obsidian-black text-obsidian-white">
      <div className="flex flex-col items-center gap-3">
        <Brand />
        <span className="mono animate-pulse text-xs text-obsidian-white/65">Loading session…</span>
      </div>
    </div>
  );
}

/// Gates the dashboard behind OAuth *only* when at least one provider is
/// configured. With no OAuth configuration the app stays usable in local
/// operator mode instead of locking the operator out.
function RequireAuth({ children }: { children: ReactNode }) {
  const { authRequired, user, loading } = useAuth();
  if (loading) {
    return <LoadingScreen />;
  }
  if (authRequired && !user) {
    return <Navigate to="/login" replace />;
  }
  return <>{children}</>;
}

// `BASE_URL` is `/` locally and `/<repo>/` on GitHub Pages, so routes resolve
// against the same prefix the assets use.
const ROUTER_BASENAME = import.meta.env.BASE_URL.replace(/\/$/, '');

export default function App() {
  return (
    <ErrorBoundary>
      <ThemeProvider>
        <AuthProvider>
          <PreferencesProvider>
            <ToastProvider>
              <BrowserRouter basename={ROUTER_BASENAME || undefined}>
                <Toaster />
                <CommandPalette />
                <Routes>
                  <Route path="/login" element={<Login />} />
                  <Route path="/auth/callback" element={<AuthCallback />} />

                  {/* Public pages share a marketing shell with a footer. */}
                  <Route element={<PublicShell />}>
                    <Route path="/" element={<Landing />} />
                    <Route path="/docs" element={<Docs />} />
                    <Route path="/about" element={<About />} />
                    <Route path="/404" element={<NotFound />} />
                    <Route path="*" element={<NotFound />} />
                  </Route>

                  {/* Operator console. */}
                  <Route
                    element={
                      <RequireAuth>
                        <AppLayout />
                      </RequireAuth>
                    }
                  >
                    <Route path="/dashboard" element={<Dashboard />} />
                    <Route path="/terminal" element={<Terminal />} />
                    <Route path="/telemetry" element={<Telemetry />} />
                    <Route path="/strategy-lab" element={<StrategyLab />} />
                    <Route path="/portfolio" element={<PortfolioLedger />} />
                    <Route path="/settings" element={<Settings />} />
                  </Route>
                </Routes>
              </BrowserRouter>
            </ToastProvider>
          </PreferencesProvider>
        </AuthProvider>
      </ThemeProvider>
    </ErrorBoundary>
  );
}
