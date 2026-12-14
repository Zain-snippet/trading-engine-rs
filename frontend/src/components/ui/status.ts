/** Status tone helpers shared by the status dot and the pages that colour by it. */

export type Tone = 'ok' | 'warn' | 'danger' | 'idle';

export const TONES: Record<Tone, { dot: string; ring: string; label: string }> = {
  ok: { dot: 'bg-emerald-400', ring: 'bg-emerald-400/50', label: 'text-emerald-400' },
  warn: { dot: 'bg-obsidian-copper', ring: 'bg-obsidian-copper/50', label: 'text-obsidian-copper' },
  danger: { dot: 'bg-red-500', ring: 'bg-red-500/50', label: 'text-red-400' },
  idle: {
    dot: 'bg-obsidian-white/30',
    ring: 'bg-obsidian-white/20',
    label: 'text-obsidian-white/50',
  },
};

/** Maps an engine lifecycle string to a status tone. */
export function toneForLifecycle(lifecycle: string): Tone {
  switch (lifecycle) {
    case 'running':
      return 'ok';
    case 'paused':
    case 'stopping':
      return 'warn';
    case 'killed':
    case 'halted':
      return 'danger';
    default:
      return 'idle';
  }
}

export function labelColor(tone: Tone): string {
  return TONES[tone].label;
}
