import type { Snapshot } from '@/types';

const SNAPSHOT_URL = '/snapshot.json';
const POLL_INTERVAL_MS = 5000;

let cachedSnapshot: Snapshot | null = null;
let listeners: Set<(snapshot: Snapshot) => void> = new Set();
let pollTimer: ReturnType<typeof setInterval> | null = null;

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

export function startSnapshotPolling(intervalMs: number = POLL_INTERVAL_MS): () => void {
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
  };
}

export function stopSnapshotPolling(): void {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
}
