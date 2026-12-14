import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { PreferencesContext, type SaveResult } from './preferences';
import { useAuth } from '@/context/auth';
import {
  DEFAULT_SETTINGS,
  fetchSettings,
  saveSettings,
  type SettingsIdentity,
  type UserSettings,
} from '@/lib/settingsClient';

/**
 * Loads the caller's dashboard preferences from the server and applies the
 * ones that affect the document (compact tables, reduced motion). Preferences
 * are persisted per identity by the API, so they survive a restart.
 */
export default function PreferencesProvider({ children }: { children: ReactNode }) {
  const { user, loading: authLoading } = useAuth();
  const [settings, setSettings] = useState<UserSettings>(DEFAULT_SETTINGS);
  const [identity, setIdentity] = useState<SettingsIdentity | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const envelope = await fetchSettings();
      setSettings({ ...DEFAULT_SETTINGS, ...envelope.settings });
      setIdentity(envelope.identity);
      setError(null);
    } catch (cause) {
      // A 401 means OAuth is configured and this browser is signed out; the
      // settings page explains that instead of pretending to have defaults.
      setError(cause instanceof Error ? cause.message : 'failed to load settings');
      setIdentity(null);
    } finally {
      setLoading(false);
    }
  }, []);

  // Re-load when the signed-in identity changes (login/logout) so preferences
  // follow the operator rather than the browser.
  useEffect(() => {
    if (authLoading) {
      return;
    }
    void refresh();
  }, [authLoading, user?.subject, refresh]);

  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle('compact', settings.compact_tables);
    root.classList.toggle('reduce-motion', settings.reduce_motion);
  }, [settings.compact_tables, settings.reduce_motion]);

  const save = useCallback(
    async (patch: Partial<UserSettings>): Promise<SaveResult> => {
      const previous = settings;
      setSaving(true);
      // Optimistic: the toggle responds immediately, then reconciles with the
      // server's stored value (or rolls back on failure).
      setSettings((current) => ({ ...current, ...patch }));
      try {
        const envelope = await saveSettings(patch);
        setSettings({ ...DEFAULT_SETTINGS, ...envelope.settings });
        setIdentity(envelope.identity);
        setError(null);
        return { ok: true };
      } catch (cause) {
        setSettings(previous);
        const message = cause instanceof Error ? cause.message : 'failed to save settings';
        return { ok: false, message };
      } finally {
        setSaving(false);
      }
    },
    [settings],
  );

  const value = useMemo(
    () => ({ settings, identity, loading, saving, error, save, refresh }),
    [settings, identity, loading, saving, error, save, refresh],
  );

  return <PreferencesContext.Provider value={value}>{children}</PreferencesContext.Provider>;
}
