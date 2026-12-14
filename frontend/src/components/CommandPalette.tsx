import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  ArrowRight,
  CornerDownLeft,
  LogOut,
  Moon,
  Search,
  Sun,
  type LucideIcon,
} from 'lucide-react';
import { useAuth } from '@/context/auth';
import { useTheme } from '@/context/theme';
import { APP_NAV } from '@/lib/navigation';
import { cn } from '@/lib/cn';

interface Command {
  id: string;
  label: string;
  hint: string;
  group: 'Navigate' | 'Actions';
  icon: LucideIcon;
  run: () => void;
}

const PUBLIC_ROUTES = [
  { to: '/', label: 'Home', hint: 'Public landing page' },
  { to: '/docs', label: 'Documentation', hint: 'Quickstart, env vars and API reference' },
  { to: '/about', label: 'About', hint: 'Architecture and principles' },
];

/**
 * Keyboard-first navigation (`Ctrl/⌘ + K`). It only runs actions that already
 * exist in the UI, so it can never reach something the pages cannot.
 */
export default function CommandPalette() {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const navigate = useNavigate();
  const { theme, setTheme } = useTheme();
  const { user, logout } = useAuth();

  const close = useCallback(() => {
    setOpen(false);
    setQuery('');
    setActive(0);
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setOpen((value) => !value);
      }
      if (event.key === 'Escape') {
        close();
      }
    };
    const onOpenEvent = () => setOpen(true);
    document.addEventListener('keydown', onKey);
    window.addEventListener('trading-engine:open-palette', onOpenEvent);
    return () => {
      document.removeEventListener('keydown', onKey);
      window.removeEventListener('trading-engine:open-palette', onOpenEvent);
    };
  }, [close]);

  useEffect(() => {
    if (open) {
      const timer = setTimeout(() => inputRef.current?.focus(), 30);
      return () => clearTimeout(timer);
    }
    return undefined;
  }, [open]);

  const commands = useMemo<Command[]>(() => {
    const go = (to: string) => {
      close();
      navigate(to);
    };
    return [
      ...APP_NAV.map<Command>((item) => ({
        id: item.to,
        label: item.label,
        hint: item.description,
        group: 'Navigate',
        icon: item.icon,
        run: () => go(item.to),
      })),
      ...PUBLIC_ROUTES.map<Command>((item) => ({
        id: item.to,
        label: item.label,
        hint: item.hint,
        group: 'Navigate',
        icon: ArrowRight,
        run: () => go(item.to),
      })),
      {
        id: 'theme',
        label: theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme',
        hint: 'Appearance preference for this browser',
        group: 'Actions',
        icon: theme === 'dark' ? Sun : Moon,
        run: () => {
          setTheme(theme === 'dark' ? 'light' : 'dark');
          close();
        },
      },
      ...(user
        ? [
            {
              id: 'logout',
              label: 'Sign out',
              hint: 'Revoke this dashboard session',
              group: 'Actions' as const,
              icon: LogOut,
              run: () => {
                void logout();
                close();
              },
            },
          ]
        : []),
    ];
  }, [navigate, theme, setTheme, user, logout, close]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) {
      return commands;
    }
    return commands.filter(
      (command) =>
        command.label.toLowerCase().includes(needle) || command.hint.toLowerCase().includes(needle),
    );
  }, [commands, query]);

  useEffect(() => {
    setActive(0);
  }, [query]);

  // Clamp the highlighted row when the result list shrinks.
  useEffect(() => {
    setActive((index) => (index >= filtered.length ? 0 : index));
  }, [filtered.length]);

  if (!open) {
    return null;
  }

  const runActive = (index: number) => {
    const command = filtered[index];
    if (command) {
      command.run();
    }
  };

  return (
    <div className="fixed inset-0 z-[60] flex items-start justify-center px-4 pt-[12vh]">
      <button
        type="button"
        aria-label="Close command palette"
        onClick={close}
        className="absolute inset-0 bg-black/60 backdrop-blur-sm animate-fade-in"
      />
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        className="animate-pop-in relative w-full max-w-lg overflow-hidden rounded-xl border border-obsidian-border bg-obsidian-container shadow-lift"
      >
        <div className="flex items-center gap-2 border-b border-obsidian-border/70 px-3">
          <Search size={14} className="shrink-0 text-obsidian-white/35" />
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'ArrowDown') {
                event.preventDefault();
                setActive((index) => Math.min(index + 1, filtered.length - 1));
              } else if (event.key === 'ArrowUp') {
                event.preventDefault();
                setActive((index) => Math.max(index - 1, 0));
              } else if (event.key === 'Enter') {
                event.preventDefault();
                runActive(active);
              }
            }}
            placeholder="Jump to a page or run an action…"
            aria-label="Search commands"
            className="h-11 w-full bg-transparent text-sm text-obsidian-white placeholder:text-obsidian-white/30 focus:outline-none"
          />
          <kbd className="hidden shrink-0 rounded border border-obsidian-border px-1.5 py-0.5 text-[9px] font-bold text-obsidian-white/35 sm:block">
            esc
          </kbd>
        </div>

        <div className="max-h-[52vh] overflow-y-auto p-1.5">
          {filtered.length === 0 ? (
            <p className="px-3 py-6 text-center text-xs text-obsidian-white/40">
              No command matches “{query}”.
            </p>
          ) : (
            filtered.map((command, index) => {
              const showGroup = index === 0 || filtered[index - 1].group !== command.group;
              return (
                <div key={`${command.group}-${command.id}`}>
                  {showGroup && (
                    <div className="px-2 pb-1 pt-2 text-[9px] font-bold uppercase tracking-[0.16em] text-obsidian-white/30">
                      {command.group}
                    </div>
                  )}
                  <button
                    type="button"
                    onMouseEnter={() => setActive(index)}
                    onClick={() => runActive(index)}
                    className={cn(
                      'flex w-full items-center gap-2.5 rounded-md px-2 py-2 text-left transition-colors',
                      index === active
                        ? 'bg-obsidian-copper/10 text-obsidian-white'
                        : 'text-obsidian-white/70 hover:bg-obsidian-border/30',
                    )}
                  >
                    <command.icon
                      size={14}
                      className={cn(
                        'shrink-0',
                        index === active ? 'text-obsidian-copper' : 'text-obsidian-white/35',
                      )}
                    />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-xs font-semibold">{command.label}</span>
                      <span className="block truncate text-[10px] text-obsidian-white/40">
                        {command.hint}
                      </span>
                    </span>
                    {index === active && (
                      <CornerDownLeft size={12} className="shrink-0 text-obsidian-copper/70" />
                    )}
                  </button>
                </div>
              );
            })
          )}
        </div>

        <div className="flex items-center justify-between border-t border-obsidian-border/70 px-3 py-1.5 text-[9px] text-obsidian-white/30">
          <span className="flex items-center gap-2">
            <span>↑↓ navigate</span>
            <span>↵ open</span>
          </span>
          <span className="mono">ctrl/⌘ + k</span>
        </div>
      </div>
    </div>
  );
}
