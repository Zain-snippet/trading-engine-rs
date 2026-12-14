import { Moon, Sun } from 'lucide-react';
import { useTheme } from '@/context/theme';

/**
 * Top-left theme switch. The sliding knob and the icon swap are animated via
 * CSS transitions so toggling between the dark and light palettes feels smooth.
 */
export default function ThemeToggle() {
  const { theme, toggleTheme } = useTheme();
  const isDark = theme === 'dark';
  const label = isDark ? 'Switch to light mode' : 'Switch to dark mode';

  return (
    <button
      type="button"
      onClick={toggleTheme}
      aria-label={label}
      title={label}
      aria-pressed={isDark}
      className="relative inline-flex h-7 w-14 shrink-0 items-center rounded-full border border-obsidian-border bg-obsidian-container transition-colors duration-300 hover:border-obsidian-copper/70 focus:outline-none focus-visible:ring-2 focus-visible:ring-obsidian-copper/60"
    >
      <span className="pointer-events-none flex w-full items-center justify-between px-2 text-obsidian-white/50">
        <Sun size={12} />
        <Moon size={12} />
      </span>
      <span
        className={`absolute left-0.5 flex h-6 w-6 items-center justify-center rounded-full bg-obsidian-copper text-obsidian-black shadow-md transition-transform duration-300 ease-[cubic-bezier(0.34,1.56,0.64,1)] ${
          isDark ? 'translate-x-0' : 'translate-x-7'
        }`}
      >
        <span key={theme} className="animate-theme-pop">
          {isDark ? <Moon size={14} /> : <Sun size={14} />}
        </span>
      </span>
    </button>
  );
}
