import { useEffect, useState } from 'react';
import {
  getLastUpdateMs,
  getStreamStatus,
  subscribeStreamStatus,
  type StreamStatus,
} from '@/lib/snapshotService';

export interface StreamState {
  status: StreamStatus;
  updatedAt: number | null;
}

/** Subscribes to the snapshot transport status (live / polling / offline). */
export function useStreamStatus(): StreamState {
  const [state, setState] = useState<StreamState>({
    status: getStreamStatus(),
    updatedAt: getLastUpdateMs(),
  });

  useEffect(
    () =>
      subscribeStreamStatus((status, updatedAt) => {
        setState({ status, updatedAt });
      }),
    [],
  );

  return state;
}
