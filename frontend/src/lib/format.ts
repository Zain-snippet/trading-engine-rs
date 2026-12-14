/** Shared formatting helpers for the dashboard surfaces. */

export function money(value: number, decimals = 2): string {
  if (!Number.isFinite(value)) {
    return '—';
  }
  return value.toLocaleString(undefined, {
    style: 'currency',
    currency: 'USD',
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}

export function signedMoney(value: number, decimals = 2): string {
  if (!Number.isFinite(value)) {
    return '—';
  }
  const sign = value > 0 ? '+' : value < 0 ? '−' : '';
  return `${sign}${money(Math.abs(value), decimals)}`;
}

export function compact(value: number): string {
  if (!Number.isFinite(value)) {
    return '—';
  }
  return Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 }).format(value);
}

/** Shortens a client order id for dense tables while keeping it recognizable. */
export function shortId(id: string, length = 10): string {
  if (id.length <= length) {
    return id;
  }
  return `${id.slice(0, length)}…`;
}

export function timeAgo(iso: string | null | undefined): string {
  if (!iso) {
    return '—';
  }
  const then = new Date(iso).getTime();
  if (!Number.isFinite(then)) {
    return '—';
  }
  const seconds = Math.max(0, Math.round((Date.now() - then) / 1000));
  if (seconds < 5) return 'just now';
  if (seconds < 60) return `${seconds}s ago`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.round(hours / 24)}d ago`;
}

export function clock(iso: string | null | undefined): string {
  if (!iso) {
    return '—';
  }
  const date = new Date(iso);
  return Number.isFinite(date.getTime()) ? date.toLocaleTimeString() : '—';
}

export function percent(part: number, total: number): string {
  if (total <= 0) {
    return '—';
  }
  return `${((part / total) * 100).toFixed(1)}%`;
}
