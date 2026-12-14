import type { ReactNode } from 'react';
import { cn } from '@/lib/cn';

/** Neutral placeholder for a section that has no data yet. */
export default function EmptyState({
  icon,
  title,
  description,
  action,
  className,
}: {
  icon?: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={cn(
        'flex h-full min-h-[9rem] flex-col items-center justify-center gap-2 px-4 py-8 text-center',
        className,
      )}
    >
      {icon && (
        <div className="flex h-11 w-11 items-center justify-center rounded-full border border-obsidian-border bg-obsidian-surface text-obsidian-white/40">
          {icon}
        </div>
      )}
      <p className="text-sm font-semibold text-obsidian-white/80">{title}</p>
      {description && (
        <p className="max-w-xs text-xs leading-relaxed text-obsidian-white/45">{description}</p>
      )}
      {action && <div className="mt-1">{action}</div>}
    </div>
  );
}
