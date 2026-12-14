import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { AuthContext, type AuthUser, type OAuthProviderInfo } from './auth';
import { clearSessionToken, getSessionToken } from '@/lib/authToken';

export default function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<AuthUser | null>(null);
  const [providers, setProviders] = useState<OAuthProviderInfo[]>([]);
  const [authRequired, setAuthRequired] = useState(false);
  const [loading, setLoading] = useState(true);

  const refresh = useCallback(async () => {
    const token = getSessionToken();
    if (!token) {
      setUser(null);
      return;
    }
    try {
      const response = await fetch('/api/auth/me', {
        headers: { Authorization: `Bearer ${token}` },
      });
      if (!response.ok) {
        clearSessionToken();
        setUser(null);
        return;
      }
      const body = (await response.json()) as { user?: AuthUser };
      setUser(body.user ?? null);
    } catch {
      setUser(null);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;

    async function bootstrap() {
      try {
        const response = await fetch('/api/auth/providers');
        if (response.ok) {
          const body = (await response.json()) as {
            providers?: OAuthProviderInfo[];
            auth_required?: boolean;
          };
          if (!cancelled) {
            setProviders(Array.isArray(body.providers) ? body.providers : []);
            setAuthRequired(Boolean(body.auth_required));
          }
        }
      } catch {
        // Leave providers empty; the UI falls back to local mode rather than
        // blocking on a transient providers fetch.
      }
      await refresh();
      if (!cancelled) {
        setLoading(false);
      }
    }

    void bootstrap();
    return () => {
      cancelled = true;
    };
  }, [refresh]);

  const login = useCallback((providerId: string) => {
    window.location.assign(`/api/auth/${encodeURIComponent(providerId)}/start`);
  }, []);

  const logout = useCallback(async () => {
    const token = getSessionToken();
    try {
      await fetch('/api/auth/logout', {
        method: 'POST',
        headers: token ? { Authorization: `Bearer ${token}` } : undefined,
      });
    } catch {
      // Even if the network call fails, clear the local session so the user is
      // not stuck on a stale identity.
    }
    clearSessionToken();
    setUser(null);
  }, []);

  const value = useMemo(
    () => ({ user, loading, providers, authRequired, login, logout, refresh }),
    [user, loading, providers, authRequired, login, logout, refresh],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}
