import { AlertTriangle, CheckCircle2, Info, X, XCircle } from 'lucide-react';
import { useToast } from '@/context/toast';
import { cn } from '@/lib/cn';

const TONE = {
  success: {
    Icon: CheckCircle2,
    ring: 'border-emerald-500/40',
    icon: 'text-emerald-400',
    bar: 'bg-emerald-400',
  },
  error: {
    Icon: XCircle,
    ring: 'border-red-500/40',
    icon: 'text-red-400',
    bar: 'bg-red-400',
  },
  warning: {
    Icon: AlertTriangle,
    ring: 'border-obsidian-copper/50',
    icon: 'text-obsidian-copper',
    bar: 'bg-obsidian-copper',
  },
  info: {
    Icon: Info,
    ring: 'border-obsidian-cyan/40',
    icon: 'text-obsidian-cyan',
    bar: 'bg-obsidian-cyan',
  },
} as const;

/** Bottom-right, animated, dismissible notifications. */
export default function Toaster() {
  const { items, dismiss } = useToast();

  return (
    <div
      className="pointer-events-none fixed bottom-4 right-4 z-50 flex w-[min(22rem,calc(100vw-2rem))] flex-col gap-2"
      aria-live="polite"
      aria-atomic="false"
    >
      {items.map((item) => {
        const tone = TONE[item.tone ?? 'info'];
        const { Icon } = tone;
        return (
          <div
            key={item.id}
            role="status"
            className={cn(
              'pointer-events-auto relative animate-toast-in overflow-hidden rounded-lg border bg-obsidian-container/95 p-3 pr-9 shadow-lift backdrop-blur',
              tone.ring,
            )}
          >
            <div className={cn('absolute left-0 top-0 h-full w-0.5', tone.bar)} />
            <div className="flex items-start gap-2.5">
              <Icon size={16} className={cn('mt-0.5 shrink-0', tone.icon)} />
              <div className="min-w-0">
                <p className="text-xs font-semibold text-obsidian-white">{item.title}</p>
                {item.description && (
                  <p className="mt-0.5 break-words text-[11px] leading-snug text-obsidian-white/60">
                    {item.description}
                  </p>
                )}
              </div>
            </div>
            <button
              type="button"
              onClick={() => dismiss(item.id)}
              aria-label="Dismiss notification"
              className="absolute right-2 top-2 rounded p-0.5 text-obsidian-white/40 transition-colors hover:text-obsidian-white"
            >
              <X size={13} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
