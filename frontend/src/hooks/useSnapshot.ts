import { useEffect, useState } from 'react';
import type { Snapshot } from '@/types';
import { fetchSnapshot, startSnapshotPolling, getCachedSnapshot, subscribeSnapshot } from '@/lib/snapshotService';

export function useSnapshot() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(getCachedSnapshot());
  const [loading, setLoading] = useState(!snapshot);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let mounted = true;

    const load = async () => {
      try {
        const data = await fetchSnapshot();
        if (mounted) setSnapshot(data);
        if (mounted) setLoading(false);
      } catch (err) {
        if (mounted) {
          setError(err instanceof Error ? err.message : 'Failed to load snapshot');
          setLoading(false);
        }
      }
    };

    load();

    const unsubscribe = subscribeSnapshot((data) => {
      if (mounted) setSnapshot(data);
      if (mounted) setLoading(false);
    });

    const stopPolling = startSnapshotPolling();

    return () => {
      mounted = false;
      unsubscribe();
      stopPolling();
    };
  }, []);

  return { snapshot, loading, error };
}
