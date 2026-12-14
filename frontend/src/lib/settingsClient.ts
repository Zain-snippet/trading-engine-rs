import { getSessionToken } from '@/lib/authToken';

/** Preferences mirrored from `GET/PUT /api/settings`. */
export interface UserSettings {
  display_name: string | null;
  notify_protection: boolean;
  compact_tables: boolean;
  reduce_motion: boolean;
}

export interface SettingsIdentity {
  subject: string;
  provider: string;
  local: boolean;
}

export interface SettingsEnvelope {
  identity: SettingsIdentity;
  settings: UserSettings;
}

export const DEFAULT_SETTINGS: UserSettings = {
  display_name: null,
  notify_protection: true,
  compact_tables: false,
  reduce_motion: false,
};

function headers(): Record<string, string> {
  const token = getSessionToken();
  return {
    'Content-Type': 'application/json',
    ...(token ? { Authorization: `Bearer ${token}` } : {}),
  };
}

async function parse<T>(response: Response): Promise<T> {
  const body = (await response.json().catch(() => null)) as { error?: string } | null;
  if (!response.ok) {
    throw new Error(body?.error ?? `${response.status} ${response.statusText}`);
  }
  return body as T;
}

/** Loads the caller's settings. Works unauthenticated in local operator mode. */
export async function fetchSettings(): Promise<SettingsEnvelope> {
  const response = await fetch('/api/settings', { headers: headers(), cache: 'no-store' });
  return parse<SettingsEnvelope>(response);
}

/** Applies a partial update and returns the persisted settings. */
export async function saveSettings(patch: Partial<UserSettings>): Promise<SettingsEnvelope> {
  const response = await fetch('/api/settings', {
    method: 'PUT',
    headers: headers(),
    body: JSON.stringify(patch),
  });
  return parse<SettingsEnvelope>(response);
}
