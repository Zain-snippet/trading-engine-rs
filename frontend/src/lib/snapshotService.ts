import type { Snapshot } from '@/types';

const SNAPSHOT_URL = '/snapshot.json';
const WS_URL = '/ws';
const POLL_INTERVAL_MS = 5000;

/**
 * Transport health for the snapshot feed. `live` means the WebSocket is open,
 * `polling` means HTTP polling is carrying the data, `offline` means the last
 * fetch failed, and `connecting` is the initial state.
 */
export type StreamStatus = 'connecting' | 'live' | 'polling' | 'offline';

let cachedSnapshot: Snapshot | null = null;
let lastUpdateMs: number | null = null;
const listeners: Set<(snapshot: Snapshot) => void> = new Set();
const statusListeners: Set<(status: StreamStatus, updatedAt: number | null) => void> = new Set();
let streamStatus: StreamStatus = 'connecting';
let pollTimer: ReturnType<typeof setInterval> | null = null;
let ws: WebSocket | null = null;
let wsReconnectTimer: ReturnType<typeof setTimeout> | null = null;
let isWsConnecting = false;

function emitStatus(next: StreamStatus): void {
  if (streamStatus === next) {
    return;
  }
  streamStatus = next;
  statusListeners.forEach((fn) => fn(streamStatus, lastUpdateMs));
}

function markUpdate(snapshot: Snapshot): void {
  cachedSnapshot = snapshot;
  lastUpdateMs = Date.now();
  listeners.forEach((fn) => fn(snapshot));
  statusListeners.forEach((fn) => fn(streamStatus, lastUpdateMs));
}

export function fetchSnapshot(): Promise<Snapshot> {
  return fetch(SNAPSHOT_URL, { cache: 'no-store' })
    .then(async (response) => {
      if (!response.ok) {
        throw new Error(`snapshot fetch failed: ${response.status} ${response.statusText}`);
      }
      return (await response.json()) as Snapshot;
    })
    .then((snapshot) => {
      markUpdate(snapshot);
      if (streamStatus !== 'live') {
        emitStatus('polling');
      }
      return snapshot;
    })
    .catch((error: unknown) => {
      if (!ws || ws.readyState !== WebSocket.OPEN) {
        emitStatus('offline');
      }
      throw error;
    });
}

export function getCachedSnapshot(): Snapshot | null {
  return cachedSnapshot;
}

export function getStreamStatus(): StreamStatus {
  return streamStatus;
}

export function getLastUpdateMs(): number | null {
  return lastUpdateMs;
}

/** Subscribes to snapshot changes, receiving the cached value immediately. */
export function subscribeSnapshot(onChange: (snapshot: Snapshot) => void): () => void {
  listeners.add(onChange);
  if (cachedSnapshot) {
    onChange(cachedSnapshot);
  }
  return () => {
    listeners.delete(onChange);
  };
}

/** Subscribes to transport-health changes. */
export function subscribeStreamStatus(
  onChange: (status: StreamStatus, updatedAt: number | null) => void,
): () => void {
  statusListeners.add(onChange);
  onChange(streamStatus, lastUpdateMs);
  return () => {
    statusListeners.delete(onChange);
  };
}

function connectWebSocket(): void {
  if (ws || isWsConnecting) return;

  isWsConnecting = true;
  const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  const wsUrl = `${protocol}//${window.location.host}${WS_URL}`;

  try {
    ws = new WebSocket(wsUrl);

    ws.onopen = () => {
      isWsConnecting = false;
      emitStatus('live');
      ws?.send(JSON.stringify({ type: 'subscribe', channel: 'snapshot' }));
    };

    ws.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data) as Snapshot;
        if (data && data.schema_version !== undefined) {
          markUpdate(data);
        }
      } catch {
        // Ignore non-JSON frames (for example keep-alive pings).
      }
    };

    ws.onclose = () => {
      ws = null;
      isWsConnecting = false;
      // Polling normally covers the gap immediately; `offline` is only reported
      // once a poll actually fails.
      emitStatus('polling');
      scheduleReconnect();
    };

    ws.onerror = () => {
      // `onclose` follows and schedules the reconnect.
    };
  } catch {
    isWsConnecting = false;
    emitStatus('polling');
    scheduleReconnect();
  }
}

function scheduleReconnect(): void {
  if (wsReconnectTimer) return;
  wsReconnectTimer = setTimeout(() => {
    wsReconnectTimer = null;
    connectWebSocket();
  }, 3000);
}

export function startSnapshotPolling(intervalMs: number = POLL_INTERVAL_MS): () => void {
  connectWebSocket();

  if (pollTimer) {
    clearInterval(pollTimer);
  }
  pollTimer = setInterval(() => {
    fetchSnapshot().catch(() => {
      // Silent on poll failure; the previous snapshot stays visible and the
      // status indicator reports the degraded transport.
    });
  }, intervalMs);
  return () => {
    if (pollTimer) {
      clearInterval(pollTimer);
      pollTimer = null;
    }
    // Keep the WebSocket open across component mounts; it is shared state.
  };
}

export function stopSnapshotPolling(): void {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
  if (wsReconnectTimer) {
    clearTimeout(wsReconnectTimer);
    wsReconnectTimer = null;
  }
  if (ws) {
    ws.close();
    ws = null;
  }
  isWsConnecting = false;
}
