const SESSION_KEY = 'trading-engine-session';

/// The dashboard session token is an identity credential issued by the OAuth
/// callback. It is separate from the engine command bearer token.
export function getSessionToken(): string | null {
  try {
    const token = window.localStorage.getItem(SESSION_KEY);
    return token && token.trim() ? token.trim() : null;
  } catch {
    return null;
  }
}

export function setSessionToken(token: string): void {
  try {
    window.localStorage.setItem(SESSION_KEY, token);
  } catch {
    // Storage may be unavailable (private mode); the session then lasts for
    // this tab only and the user can still sign in again.
  }
}

export function clearSessionToken(): void {
  try {
    window.localStorage.removeItem(SESSION_KEY);
  } catch {
    // Ignore storage failures.
  }
}
