import { useEffect, useRef, useState } from 'react';
import { cn } from '@/lib/cn';

function prefersReducedMotion(): boolean {
  return (
    document.documentElement.classList.contains('reduce-motion') ||
    window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true
  );
}

/**
 * Tweens between values with an ease-out curve so a changing metric reads as a
 * change rather than a flicker. Falls back to the final value when motion is
 * reduced.
 */
export default function AnimatedNumber({
  value,
  decimals = 2,
  prefix = '',
  suffix = '',
  durationMs = 500,
  className,
}: {
  value: number;
  decimals?: number;
  prefix?: string;
  suffix?: string;
  durationMs?: number;
  className?: string;
}) {
  const [display, setDisplay] = useState(value);
  const fromRef = useRef(value);
  const frameRef = useRef<number | null>(null);

  useEffect(() => {
    const from = fromRef.current;
    const to = Number.isFinite(value) ? value : 0;
    if (from === to || prefersReducedMotion()) {
      fromRef.current = to;
      setDisplay(to);
      return;
    }

    const start = performance.now();
    const tick = (now: number) => {
      const progress = Math.min((now - start) / durationMs, 1);
      const eased = 1 - Math.pow(1 - progress, 3);
      setDisplay(from + (to - from) * eased);
      if (progress < 1) {
        frameRef.current = requestAnimationFrame(tick);
      } else {
        fromRef.current = to;
      }
    };
    frameRef.current = requestAnimationFrame(tick);

    return () => {
      if (frameRef.current !== null) {
        cancelAnimationFrame(frameRef.current);
      }
      fromRef.current = to;
    };
  }, [value, durationMs]);

  const safe = Number.isFinite(display) ? display : 0;
  return (
    <span className={cn('mono', className)}>
      {prefix}
      {safe.toFixed(decimals)}
      {suffix}
    </span>
  );
}
