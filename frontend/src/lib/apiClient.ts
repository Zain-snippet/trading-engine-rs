/**
 * Authenticated client for the server's mutating control routes.
 *
 * In local development the Vite dev proxy injects the `ENGINE_API_TOKEN`
 * bearer token into `/api/*` requests (see `vite.config.ts`), so the browser
 * never has to hold the secret. When the UI talks to the server without that
 * proxy, set `VITE_ENGINE_API_TOKEN` so the client can send it directly.
 */

/** Control commands accepted by `/api/control/*`. */
export type ControlCommand = 'pause' | 'resume' | 'start' | 'stop' | 'kill';

export interface ControlResult {
  ok: boolean;
  /** Human-readable error when `ok` is false. */
  message?: string;
}

function authHeaders(): Record<string, string> {
  const token = import.meta.env.VITE_ENGINE_API_TOKEN;
  return token ? { Authorization: `Bearer ${token}` } : {};
}

/** Sends a control command to the engine through the authenticated API. */
export async function sendControl(command: ControlCommand): Promise<ControlResult> {
  try {
    const response = await fetch(`/api/control/${command}`, {
      method: 'POST',
      headers: authHeaders(),
    });
    if (!response.ok) {
      const body = (await response.json().catch(() => null)) as { error?: string } | null;
      return {
        ok: false,
        message: body?.error ?? `${response.status} ${response.statusText}`,
      };
    }
    return { ok: true };
  } catch (error) {
    return {
      ok: false,
      message: error instanceof Error ? error.message : 'control request failed',
    };
  }
}
