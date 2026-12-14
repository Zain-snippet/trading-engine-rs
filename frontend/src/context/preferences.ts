import { createContext, useContext } from 'react';
import type { SettingsIdentity, UserSettings } from '@/lib/settingsClient';

export interface SaveResult {
  ok: boolean;
  message?: string;
}

export interface PreferencesContextValue {
  settings: UserSettings;
  identity: SettingsIdentity | null;
  loading: boolean;
  saving: boolean;
  /** Why settings could not be loaded (for example "sign in required"). */
  error: string | null;
  save: (patch: Partial<UserSettings>) => Promise<SaveResult>;
  refresh: () => Promise<void>;
}

export const PreferencesContext = createContext<PreferencesContextValue | undefined>(undefined);

export function usePreferences(): PreferencesContextValue {
  const context = useContext(PreferencesContext);
  if (!context) {
    throw new Error('usePreferences must be used within a PreferencesProvider');
  }
  return context;
}
