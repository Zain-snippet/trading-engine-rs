import { cn } from '@/lib/cn';

/** Accessible switch used by the settings page. */
export default function Toggle({
  checked,
  onChange,
  label,
  description,
  disabled = false,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
  description?: string;
  disabled?: boolean;
}) {
  return (
    <label
      className={cn(
        'flex cursor-pointer items-start justify-between gap-4 rounded-md border border-obsidian-border/70 bg-obsidian-surface/50 px-3 py-2.5 transition-colors',
        disabled ? 'cursor-not-allowed opacity-60' : 'hover:border-obsidian-copper/40',
      )}
    >
      <span className="min-w-0">
        <span className="block text-xs font-semibold text-obsidian-white/90">{label}</span>
        {description && (
          <span className="mt-0.5 block text-[11px] leading-snug text-obsidian-white/45">
            {description}
          </span>
        )}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          'relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors duration-300',
          checked
            ? 'border-obsidian-copper/70 bg-obsidian-copper'
            : 'border-obsidian-border bg-obsidian-container',
        )}
      >
        <span
          className={cn(
            'absolute h-3.5 w-3.5 rounded-full bg-obsidian-white shadow transition-transform duration-300 ease-spring',
            checked ? 'translate-x-[1.15rem] bg-obsidian-black' : 'translate-x-[0.15rem]',
          )}
        />
      </button>
    </label>
  );
}
