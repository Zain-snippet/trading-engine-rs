import type { ReactNode } from 'react';
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import Terminal from './pages/Terminal';
import Telemetry from './pages/Telemetry';
import StrategyLab from './pages/StrategyLab';
import PortfolioLedger from './pages/PortfolioLedger';
import Hero from './pages/Hero';
import Login from './pages/Login';
import AuthCallback from './pages/AuthCallback';
import AppLayout from './components/Layout';
import { ErrorBoundary } from './components/ErrorBoundary';
import ThemeProvider from './context/ThemeProvider';
import AuthProvider from './context/AuthProvider';
import { useAuth } from './context/auth';

function LoadingScreen() {
  return (
    <div className="min-h-screen bg-obsidian-black text-obsidian-white font-sora flex items-center justify-center">
      <span className="font-mono text-sm text-obsidian-white/60">Loading…</span>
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

export default function App() {
  return (
    <ErrorBoundary>
      <ThemeProvider>
        <AuthProvider>
          <BrowserRouter>
            <Routes>
              <Route path="/login" element={<Login />} />
              <Route path="/auth/callback" element={<AuthCallback />} />
              <Route
                element={
                  <RequireAuth>
                    <AppLayout />
                  </RequireAuth>
                }
              >
                <Route path="/" element={<Hero />} />
                <Route path="/terminal" element={<Terminal />} />
                <Route path="/telemetry" element={<Telemetry />} />
                <Route path="/strategy-lab" element={<StrategyLab />} />
                <Route path="/portfolio" element={<PortfolioLedger />} />
              </Route>
            </Routes>
          </BrowserRouter>
        </AuthProvider>
      </ThemeProvider>
    </ErrorBoundary>
  );
}
