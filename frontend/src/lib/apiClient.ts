/**
 * Authenticated client for the server's mutating control routes.
 *
 * In local development the Vite dev proxy injects the `ENGINE_API_TOKEN`
 * bearer token into `/api/*` requests (see `vite.config.ts`), so the browser
 * never has to hold the secret. When the UI talks to the server without that
 * proxy, set `VITE_ENGINE_API_TOKEN` so the client can send it directly.
 *
 * Nothing here ever reports a fabricated success: if the server refuses a
 * command the response is passed through verbatim, including the `503` a
 * monitoring-only server returns when no engine is hosted.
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

async function jsonHeaders(): Promise<Record<string, string>> {
  return { 'Content-Type': 'application/json', ...authHeaders() };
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

export interface PlaceOrderInput {
  symbol: string;
  side: 'BUY' | 'SELL';
  /** Base-asset quantity as a decimal string, exactly as the exchange expects. */
  quantity: string;
  /** Optional reference mark used by the pre-trade risk gate. */
  price?: string;
}

export interface MutateOrderResult {
  ok: boolean;
  status?: string;
  /** Server-provided explanation (validation, kill switch, 503, …). */
  message?: string;
  httpStatus?: number;
}

/** Places a MARKET order through the hosted engine. */
export async function placeMarketOrder(input: PlaceOrderInput): Promise<MutateOrderResult> {
  try {
    const response = await fetch('/api/orders', {
      method: 'POST',
      headers: await jsonHeaders(),
      body: JSON.stringify({
        symbol: input.symbol,
        side: input.side,
        order_type: 'MARKET',
        quantity: input.quantity,
        ...(input.price ? { price: input.price } : {}),
      }),
    });
    const body = (await response.json().catch(() => null)) as
      | { error?: string; status?: string }
      | null;
    if (!response.ok) {
      return {
        ok: false,
        httpStatus: response.status,
        status: body?.status,
        message: body?.error ?? `${response.status} ${response.statusText}`,
      };
    }
    return { ok: true, httpStatus: response.status, status: body?.status };
  } catch (error) {
    return { ok: false, message: error instanceof Error ? error.message : 'order request failed' };
  }
}

/** Cancels a tracked order through the hosted engine. */
export async function cancelOrder(clientOrderId: string): Promise<MutateOrderResult> {
  try {
    const response = await fetch(`/api/orders/${encodeURIComponent(clientOrderId)}`, {
      method: 'DELETE',
      headers: authHeaders(),
    });
    const body = (await response.json().catch(() => null)) as { error?: string } | null;
    if (!response.ok) {
      return {
        ok: false,
        httpStatus: response.status,
        message: body?.error ?? `${response.status} ${response.statusText}`,
      };
    }
    return { ok: true, httpStatus: response.status };
  } catch (error) {
    return {
      ok: false,
      message: error instanceof Error ? error.message : 'cancel request failed',
    };
  }
}
