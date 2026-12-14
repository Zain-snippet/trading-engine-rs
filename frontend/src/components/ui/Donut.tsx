import { cn } from '@/lib/cn';

/**
 * Win/loss donut built from the engine's real closed-trade counts. With no
 * closed trades it renders a neutral ring instead of inventing a ratio.
 */
export default function Donut({
  wins,
  losses,
  size = 132,
  className,
}: {
  wins: number;
  losses: number;
  size?: number;
  className?: string;
}) {
  const total = wins + losses;
  const radius = 42;
  const circumference = 2 * Math.PI * radius;
  const winShare = total > 0 ? wins / total : 0;
  const winLength = circumference * winShare;
  const lossLength = total > 0 ? circumference - winLength : 0;
  const rate = total > 0 ? Math.round(winShare * 100) : null;

  return (
    <div className={cn('relative', className)} style={{ width: size, height: size }}>
      <svg viewBox="0 0 100 100" className="-rotate-90" width={size} height={size} role="img"
        aria-label={rate === null ? 'No closed trades yet' : `Win rate ${rate} percent`}>
        <circle
          cx="50"
          cy="50"
          r={radius}
          fill="none"
          strokeWidth="8"
          className="stroke-obsidian-border/60"
        />
        {total > 0 && (
          <>
            <circle
              cx="50"
              cy="50"
              r={radius}
              fill="none"
              strokeWidth="8"
              strokeLinecap="round"
              strokeDasharray={`${winLength} ${circumference}`}
              className="stroke-obsidian-cyan transition-[stroke-dasharray] duration-700"
            />
            <circle
              cx="50"
              cy="50"
              r={radius}
              fill="none"
              strokeWidth="8"
              strokeLinecap="round"
              strokeDasharray={`${lossLength} ${circumference}`}
              strokeDashoffset={-winLength}
              className="stroke-obsidian-copper/80 transition-[stroke-dasharray] duration-700"
            />
          </>
        )}
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center">
        <span className="mono text-2xl font-semibold">
          {rate === null ? '—' : `${rate}%`}
        </span>
        <span className="text-[9px] font-semibold uppercase tracking-[0.16em] text-obsidian-white/65">
          {total === 0 ? 'no trades' : 'win rate'}
        </span>
      </div>
    </div>
  );
}
