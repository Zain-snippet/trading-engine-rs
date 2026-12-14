import { createContext, useContext } from 'react';

export interface AuthUser {
  provider: string;
  subject: string;
  email: string | null;
  name: string | null;
  picture: string | null;
  expires_at_ms: number;
}

export interface OAuthProviderInfo {
  id: string;
  label: string;
  configured: boolean;
  login_url: string;
}

export interface AuthContextValue {
  user: AuthUser | null;
  loading: boolean;
  providers: OAuthProviderInfo[];
  authRequired: boolean;
  login: (providerId: string) => void;
  logout: () => Promise<void>;
  refresh: () => Promise<void>;
}

export const AuthContext = createContext<AuthContextValue | undefined>(undefined);

export function useAuth(): AuthContextValue {
  const context = useContext(AuthContext);
  if (!context) {
    throw new Error('useAuth must be used within an AuthProvider');
  }
  return context;
}
