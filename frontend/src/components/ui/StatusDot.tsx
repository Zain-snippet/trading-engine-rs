import { cn } from '@/lib/cn';
import { TONES, type Tone } from './status';

/** Status dot with an optional pulsing halo. */
export default function StatusDot({
  tone = 'idle',
  pulse = false,
  className,
}: {
  tone?: Tone;
  pulse?: boolean;
  className?: string;
}) {
  const colors = TONES[tone];
  return (
    <span className={cn('relative inline-flex h-2 w-2 shrink-0', className)} aria-hidden="true">
      {pulse && (
        <span
          className={cn('absolute inline-flex h-full w-full animate-ping-slow rounded-full', colors.ring)}
        />
      )}
      <span className={cn('relative inline-flex h-2 w-2 rounded-full', colors.dot)} />
    </span>
  );
}
