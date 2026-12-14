import { useEffect, useState } from 'react';

export interface HealthInfo {
  status: string;
  environment: string;
  uptime_ms: number;
  protective_mode: string;
  monitoring_source: string;
  lifecycle: string;
  version: string;
  auth_required: boolean;
  execution_hosted: boolean;
}

/**
 * Polls `/api/health` for coarse server facts the snapshot does not carry
 * (version, whether a live engine is hosted). Unlike the snapshot stream this
 * is a plain, low-frequency request.
 */
export function useHealth(intervalMs = 15000) {
  const [health, setHealth] = useState<HealthInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let mounted = true;

    const load = async () => {
      try {
        const response = await fetch('/api/health', { cache: 'no-store' });
        if (!response.ok) {
          throw new Error(`${response.status} ${response.statusText}`);
        }
        const body = (await response.json()) as HealthInfo;
        if (mounted) {
          setHealth(body);
          setError(null);
        }
      } catch (cause) {
        if (mounted) {
          setError(cause instanceof Error ? cause.message : 'health request failed');
        }
      }
    };

    void load();
    const timer = setInterval(load, intervalMs);
    return () => {
      mounted = false;
      clearInterval(timer);
    };
  }, [intervalMs]);

  return { health, error };
}
