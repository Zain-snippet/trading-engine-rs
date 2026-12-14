import type { ReactNode } from 'react';
import { cn } from '@/lib/cn';

type Tone = 'default' | 'cyan' | 'copper' | 'danger' | 'muted';

const TONES: Record<Tone, string> = {
  default: 'text-obsidian-white',
  cyan: 'text-obsidian-cyan',
  copper: 'text-obsidian-copper',
  danger: 'text-red-400',
  muted: 'text-obsidian-white/60',
};

/** Compact labelled metric with an optional icon and hint line. */
export default function StatCard({
  label,
  value,
  hint,
  icon,
  tone = 'default',
  className,
  children,
}: {
  label: string;
  value: ReactNode;
  hint?: ReactNode;
  icon?: ReactNode;
  tone?: Tone;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <div className={cn('bento-card bento-card-hover group overflow-hidden p-4', className)}>
      <div className="flex items-start justify-between gap-2">
        <span className="text-[10px] font-semibold uppercase tracking-[0.14em] text-obsidian-white/45">
          {label}
        </span>
        {icon && (
          <span className="text-obsidian-white/35 transition-colors duration-200 group-hover:text-obsidian-cyan">
            {icon}
          </span>
        )}
      </div>
      <div className={cn('mt-2 font-mono text-2xl font-semibold tracking-tight', TONES[tone])}>
        {value}
      </div>
      {hint && <div className="mt-1 text-[11px] text-obsidian-white/45">{hint}</div>}
      {children}
    </div>
  );
}
