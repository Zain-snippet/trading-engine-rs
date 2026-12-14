import type { Snapshot } from '@/types';

const SNAPSHOT_URL = '/snapshot.json';
const WS_URL = '/ws';
const POLL_INTERVAL_MS = 5000;

let cachedSnapshot: Snapshot | null = null;
const listeners: Set<(snapshot: Snapshot) => void> = new Set();
let pollTimer: ReturnType<typeof setInterval> | null = null;
let ws: WebSocket | null = null;
let wsReconnectTimer: ReturnType<typeof setTimeout> | null = null;
let isWsConnecting = false;

export function fetchSnapshot(): Promise<Snapshot> {
  return fetch(SNAPSHOT_URL, { cache: 'no-store' })
    .then(async (response) => {
      if (!response.ok) {
        throw new Error(`snapshot fetch failed: ${response.status} ${response.statusText}`);
      }
      return (await response.json()) as Snapshot;
    })
    .then((snapshot) => {
      cachedSnapshot = snapshot;
      listeners.forEach((fn) => fn(snapshot));
      return snapshot;
    });
}

export function getCachedSnapshot(): Snapshot | null {
  return cachedSnapshot;
}

export function subscribeSnapshot(onChange: (snapshot: Snapshot) => void): () => void {
  listeners.add(onChange);
  if (cachedSnapshot) {
    onChange(cachedSnapshot);
  }
  return () => {
    listeners.delete(onChange);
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
      console.log('[WS] Connected to snapshot stream');
      isWsConnecting = false;
      // Request initial snapshot on connect
      ws?.send(JSON.stringify({ type: 'subscribe', channel: 'snapshot' }));
    };
    
    ws.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data) as Snapshot;
        if (data && data.schema_version !== undefined) {
          cachedSnapshot = data;
          listeners.forEach((fn) => fn(data));
        }
      } catch (e) {
        // Ignore non-JSON messages
      }
    };
    
    ws.onclose = () => {
      console.log('[WS] Disconnected, scheduling reconnect');
      ws = null;
      isWsConnecting = false;
      scheduleReconnect();
    };
    
    ws.onerror = (error) => {
      console.warn('[WS] Error:', error);
    };
  } catch (e) {
    console.warn('[WS] Failed to create WebSocket:', e);
    isWsConnecting = false;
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
  // Start WebSocket connection
  connectWebSocket();
  
  // Fallback polling for environments where WS may not work
  if (pollTimer) {
    clearInterval(pollTimer);
  }
  pollTimer = setInterval(() => {
    fetchSnapshot().catch(() => {
      // Silent on poll failure; last known state remains visible
    });
  }, intervalMs);
  return () => {
    if (pollTimer) {
      clearInterval(pollTimer);
      pollTimer = null;
    }
    // Don't close WebSocket on cleanup - let it persist across component mounts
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