import { Link } from 'react-router-dom';
import { cn } from '@/lib/cn';

/** Product wordmark. Links home; the monogram is decorative. */
export default function Brand({
  to = '/',
  compact = false,
  className,
}: {
  to?: string;
  compact?: boolean;
  className?: string;
}) {
  return (
    <Link
      to={to}
      className={cn('group flex items-center gap-2.5', className)}
      aria-label="TradingEngine home"
    >
      <span className="relative flex h-8 w-8 items-center justify-center rounded bg-obsidian-copper text-xs font-bold text-obsidian-black shadow-glow-copper transition-transform duration-300 group-hover:-rotate-6">
        TE
      </span>
      {!compact && (
        <span className="text-lg font-bold tracking-tight">
          Trading<span className="text-obsidian-cyan">Engine</span>
        </span>
      )}
    </Link>
  );
}
