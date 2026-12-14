import { useEffect, useRef, useState } from 'react';
import { NavLink, Outlet, useLocation, useNavigate } from 'react-router-dom';
import {
  ChevronRight,
  LogIn,
  LogOut,
  Menu,
  RefreshCw,
  Search,
  Settings2,
  ShieldAlert,
  ShieldCheck,
  X,
} from 'lucide-react';
import ThemeToggle from '@/components/ThemeToggle';
import Brand from '@/components/Brand';
import SiteFooter from '@/components/SiteFooter';
import SkipLink from '@/components/SkipLink';
import StatusDot from '@/components/ui/StatusDot';
import { toneForLifecycle } from '@/components/ui/status';
import PageTransition from '@/components/ui/PageTransition';
import { useSnapshot } from '@/hooks/useSnapshot';
import { useStreamStatus } from '@/hooks/useStreamStatus';
import { useAuth } from '@/context/auth';
import { usePreferences } from '@/context/preferences';
import { useToast } from '@/context/toast';
import { APP_NAV, navItemFor } from '@/lib/navigation';
import { cn } from '@/lib/cn';

/// Presentation for the engine's *actual* protective mode. `ExchangeNative` is
/// the only mode that keeps positions protected while the process is offline, so
/// it is the only one shown as reassuring.
function protectiveBadge(mode: string) {
  switch (mode) {
    case 'ExchangeNative':
      return {
        label: 'Exchange-native',
        full: 'Exchange-native protection',
        className: 'border-obsidian-cyan/40 text-obsidian-cyan',
        Icon: ShieldCheck,
        unsafe: false,
      };
    case 'ProcessPolledUnattendedUnsafe':
      return {
        label: 'Unattended · unsafe',
        full: 'Process-polled · unattended (unsafe)',
        className: 'border-red-500/70 text-danger',
        Icon: ShieldAlert,
        unsafe: true,
      };
    case 'ProcessPolled':
      return {
        label: 'Process-polled',
        full: 'Process-polled protection',
        className: 'border-obsidian-copper/60 text-obsidian-copper',
        Icon: ShieldAlert,
        unsafe: false,
      };
    case 'NoOpenPositions':
      return {
        label: 'No open positions',
        full: 'No open positions',
        className: 'border-obsidian-border text-obsidian-white/65',
        Icon: ShieldCheck,
        unsafe: false,
      };
    default:
      return {
        label: mode,
        full: `Protection: ${mode}`,
        className: 'border-obsidian-border text-obsidian-white/65',
        Icon: ShieldAlert,
        unsafe: false,
      };
  }
}

const STREAM_LABEL = {
  connecting: 'connecting',
  live: 'live stream',
  polling: 'polling',
  offline: 'offline',
} as const;

const STREAM_TONE = {
  connecting: 'idle',
  live: 'ok',
  polling: 'warn',
  offline: 'danger',
} as const;

function uptimeLabel(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms)) {
    return '—';
  }
  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) {
    return `${hours}h ${String(minutes).padStart(2, '0')}m`;
  }
  return `${minutes}m ${String(seconds).padStart(2, '0')}s`;
}

function AccountAvatar({
  picture,
  initials,
  size = 26,
}: {
  picture?: string | null;
  initials: string;
  size?: number;
}) {
  if (picture) {
    return (
      <img
        src={picture}
        alt=""
        referrerPolicy="no-referrer"
        className="rounded-full object-cover"
        style={{ width: size, height: size }}
      />
    );
  }
  return (
    <span
      aria-hidden="true"
      className="flex items-center justify-center rounded-full bg-obsidian-cyan/15 font-bold text-obsidian-cyan"
      style={{ width: size, height: size, fontSize: Math.max(9, size * 0.4) }}
    >
      {initials}
    </span>
  );
}

export default function AppLayout() {
  const navigate = useNavigate();
  const location = useLocation();
  const { snapshot } = useSnapshot();
  const { status: streamStatus, updatedAt } = useStreamStatus();
  const { user, logout, authRequired } = useAuth();
  const { settings } = usePreferences();
  const { toast } = useToast();

  const [drawerOpen, setDrawerOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  const unsafeNotified = useRef(false);

  const displayName =
    settings.display_name?.trim() ||
    user?.name?.trim() ||
    user?.email?.split('@')[0] ||
    user?.subject ||
    'Local operator';
  const providerLabel = user?.provider
    ? user.provider.charAt(0).toUpperCase() + user.provider.slice(1)
    : 'local mode';
  const initials = displayName.slice(0, 2).toUpperCase();

  const lifecycle = snapshot?.server?.lifecycle ?? 'unknown';
  const lifecycleTone = toneForLifecycle(lifecycle);
  const protection = protectiveBadge(snapshot?.server?.protective_mode ?? 'Unknown');
  const current = navItemFor(location.pathname);

  // Close transient UI whenever the route changes.
  useEffect(() => {
    setDrawerOpen(false);
    setMenuOpen(false);
  }, [location.pathname]);

  // Escape closes the mobile drawer, and the body stops scrolling behind it.
  useEffect(() => {
    if (!drawerOpen) {
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setDrawerOpen(false);
      }
    };
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    document.addEventListener('keydown', onKey);
    return () => {
      document.body.style.overflow = previousOverflow;
      document.removeEventListener('keydown', onKey);
    };
  }, [drawerOpen]);

  // Dismiss the account menu on outside click or Escape.
  useEffect(() => {
    if (!menuOpen) {
      return;
    }
    const onPointer = (event: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(event.target as Node)) {
        setMenuOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setMenuOpen(false);
      }
    };
    document.addEventListener('mousedown', onPointer);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onPointer);
      document.removeEventListener('keydown', onKey);
    };
  }, [menuOpen]);

  // Respect the "protection warnings" preference: surface a degraded posture
  // once per session rather than on every snapshot tick.
  useEffect(() => {
    if (protection.unsafe && settings.notify_protection && !unsafeNotified.current) {
      unsafeNotified.current = true;
      toast({
        tone: 'warning',
        title: 'Protection degraded',
        description:
          'Open positions are guarded only by this process polling prices. Restart the engine or place an exchange-native stop.',
      });
    }
  }, [protection.unsafe, settings.notify_protection, toast]);

  const navLinkClass = ({ isActive }: { isActive: boolean }) =>
    cn(
      'group relative flex items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition-all duration-200',
      isActive
        ? 'bg-obsidian-copper/10 text-obsidian-white'
        : 'text-obsidian-white/65 hover:bg-obsidian-border/40 hover:text-obsidian-white',
    );

  const navContent = (
    <>
      <nav className="flex-1 space-y-0.5 overflow-y-auto px-2 py-3" aria-label="Primary">
        {APP_NAV.filter((item) => item.to !== '/settings').map((item) => (
          <NavLink key={item.to} to={item.to} className={navLinkClass}>
            {({ isActive }) => (
              <>
                {isActive && (
                  <span className="absolute left-0 top-1/2 h-4 w-0.5 -translate-y-1/2 rounded-full bg-obsidian-copper" />
                )}
                <item.icon
                  size={15}
                  className={cn(
                    'shrink-0 transition-colors',
                    isActive ? 'text-obsidian-copper' : 'text-obsidian-white/65 group-hover:text-obsidian-white/70',
                  )}
                />
                <span className="flex-1">{item.label}</span>
                {isActive && <ChevronRight size={13} className="text-obsidian-copper/70" />}
              </>
            )}
          </NavLink>
        ))}
      </nav>
      <div className="space-y-1 border-t border-obsidian-border/70 p-2">
        <NavLink to="/settings" className={navLinkClass}>
          {({ isActive }) => (
            <>
              <Settings2
                size={15}
                className={isActive ? 'text-obsidian-copper' : 'text-obsidian-white/65'}
              />
              <span className="flex-1">Settings</span>
            </>
          )}
        </NavLink>
        {user ? (
          <button
            type="button"
            onClick={() => void logout()}
            className="flex w-full items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium text-obsidian-white/65 transition-colors hover:bg-red-500/10 hover:text-danger"
          >
            <LogOut size={15} /> Sign out
          </button>
        ) : (
          <button
            type="button"
            onClick={() => navigate('/login')}
            className="flex w-full items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium text-obsidian-white/65 transition-colors hover:bg-obsidian-border/40 hover:text-obsidian-white"
          >
            <LogIn size={15} /> Sign in
          </button>
        )}
        <div className="mt-1 flex items-center gap-2 rounded-md border border-obsidian-border/70 bg-obsidian-surface/60 px-2 py-1.5">
          <AccountAvatar picture={user?.picture} initials={initials} size={24} />
          <div className="min-w-0 leading-tight">
            <div className="truncate text-[11px] font-semibold text-obsidian-white/85">{displayName}</div>
            <div className="truncate text-[9px] uppercase tracking-wider text-obsidian-white/65">
              {providerLabel}
            </div>
          </div>
        </div>
      </div>
    </>
  );

  return (
    <div className="flex min-h-screen bg-obsidian-black text-obsidian-white">
      <SkipLink />
      {/* Desktop sidebar */}
      <aside className="sticky top-0 hidden h-screen w-60 shrink-0 flex-col border-r border-obsidian-border/70 bg-obsidian-surface/40 lg:flex">
        <div className="flex h-16 items-center border-b border-obsidian-border/70 px-4">
          <Brand />
        </div>
        {navContent}
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="sticky top-0 z-30 border-b border-obsidian-border/70 bg-obsidian-black/80 backdrop-blur">
          <div className="flex h-14 items-center gap-2 px-3 sm:px-5">
            <ThemeToggle />
            <button
              type="button"
              onClick={() => setDrawerOpen(true)}
              aria-label="Open navigation"
              className="flex h-8 w-8 items-center justify-center rounded-md border border-obsidian-border text-obsidian-white/70 lg:hidden"
            >
              <Menu size={15} />
            </button>

            <div className="flex min-w-0 items-center gap-1.5 text-[12px]">
              <span className="hidden text-obsidian-white/65 sm:inline">app</span>
              <ChevronRight size={12} className="hidden text-obsidian-white/65 sm:inline" />
              <span className="truncate font-semibold text-obsidian-white/85">
                {current?.label ?? 'Dashboard'}
              </span>
              {current && (
                <span className="hidden truncate text-obsidian-white/65 md:inline">
                  · {current.description}
                </span>
              )}
            </div>

            <div className="ml-auto flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => window.dispatchEvent(new Event('trading-engine:open-palette'))}
                aria-label="Search commands (⌘K)"
                title="Search commands (Ctrl/⌘ + K)"
                className="flex h-8 items-center gap-1.5 rounded-md border border-obsidian-border px-2 text-obsidian-white/65 transition-colors hover:border-obsidian-copper/60 hover:text-obsidian-copper"
              >
                <Search size={13} />
                <kbd aria-hidden="true" className="hidden text-[9px] font-bold lg:inline">
                  ⌘K
                </kbd>
              </button>
              <span
                className="hidden items-center gap-1.5 rounded-full border border-obsidian-border px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider text-obsidian-white/65 sm:flex"
                title={`Snapshot stream: ${STREAM_LABEL[streamStatus]}${
                  updatedAt ? ` · updated ${new Date(updatedAt).toLocaleTimeString()}` : ''
                }`}
              >
                <StatusDot tone={STREAM_TONE[streamStatus]} pulse={streamStatus !== 'offline'} />
                {STREAM_LABEL[streamStatus]}
              </span>
              <span
                className="hidden items-center gap-1.5 rounded-full border border-obsidian-border px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider text-obsidian-white/65 md:flex"
                title="Engine lifecycle"
              >
                <StatusDot tone={lifecycleTone} pulse={lifecycle === 'running'} />
                {lifecycle}
              </span>
              <span
                className={cn(
                  'hidden items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider xl:flex',
                  protection.className,
                )}
                title={protection.full}
              >
                <protection.Icon size={11} />
                {protection.label}
              </span>
              <span className="hidden font-mono text-[10px] text-obsidian-white/65 xl:inline">
                up {uptimeLabel(snapshot?.server?.uptime_ms)}
              </span>

              <div className="relative ml-1" ref={menuRef}>
                <button
                  type="button"
                  onClick={() => setMenuOpen((value) => !value)}
                  aria-haspopup="menu"
                  aria-expanded={menuOpen}
                  aria-label={`${initials} ${displayName} — account menu`}
                  className="flex items-center gap-1.5 rounded-full border border-obsidian-border bg-obsidian-container py-0.5 pl-0.5 pr-2 transition-colors hover:border-obsidian-copper/60"
                >
                  <AccountAvatar picture={user?.picture} initials={initials} size={24} />{' '}
                  <span className="hidden max-w-[7rem] truncate text-[11px] font-semibold text-obsidian-white/80 sm:inline">
                    {displayName}
                  </span>
                </button>

                {menuOpen && (
                  <div
                    role="menu"
                    className="animate-pop-in absolute right-0 mt-2 w-60 overflow-hidden rounded-lg border border-obsidian-border bg-obsidian-container shadow-lift"
                  >
                    <div className="border-b border-obsidian-border/70 px-3 py-2.5">
                      <p className="truncate text-xs font-semibold">{displayName}</p>
                      <p className="truncate text-[10px] text-obsidian-white/65">
                        {user?.email ?? (user ? user.subject : 'local operator mode')}
                      </p>
                      <p className="mt-1 text-[9px] uppercase tracking-wider text-obsidian-white/65">
                        {providerLabel}
                      </p>
                    </div>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => navigate('/settings')}
                      className="flex w-full items-center gap-2 px-3 py-2 text-left text-xs text-obsidian-white/70 hover:bg-obsidian-surface hover:text-obsidian-white"
                    >
                      <Settings2 size={13} /> Settings
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => navigate('/docs')}
                      className="flex w-full items-center gap-2 px-3 py-2 text-left text-xs text-obsidian-white/70 hover:bg-obsidian-surface hover:text-obsidian-white"
                    >
                      <RefreshCw size={13} /> Documentation
                    </button>
                    {user ? (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => void logout()}
                        className="flex w-full items-center gap-2 border-t border-obsidian-border/70 px-3 py-2 text-left text-xs text-obsidian-white/65 hover:bg-red-500/10 hover:text-danger"
                      >
                        <LogOut size={13} /> Sign out
                      </button>
                    ) : (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => navigate('/login')}
                        className="flex w-full items-center gap-2 border-t border-obsidian-border/70 px-3 py-2 text-left text-xs text-obsidian-white/65 hover:bg-obsidian-surface hover:text-obsidian-white"
                      >
                        <LogIn size={13} /> Sign in{authRequired ? '' : ' (optional)'}
                      </button>
                    )}
                  </div>
                )}
              </div>
            </div>
          </div>

          {protection.unsafe && (
            <div className="border-t border-red-500/40 bg-red-500/10 text-[11px] text-danger">
              <div className="flex items-center gap-2 px-3 py-1.5 sm:px-5">
                <ShieldAlert size={13} className="shrink-0" />
                <span className="min-w-0 truncate sm:whitespace-normal">
                  Open positions are protected only by this process polling prices. A stop will not
                  execute until the engine restarts; place an exchange-native stop order.
                </span>
              </div>
            </div>
          )}
        </header>

        <main
          id="main"
          className="mx-auto w-full max-w-[1400px] flex-1 px-3 py-5 sm:px-5 lg:px-6"
        >
          <PageTransition>
            <Outlet context={{ snapshot }} />
          </PageTransition>
        </main>

        <SiteFooter variant="app" />
      </div>

      {/* Mobile drawer */}
      {drawerOpen && (
        <div className="fixed inset-0 z-40 lg:hidden">
          <button
            type="button"
            aria-label="Close navigation"
            onClick={() => setDrawerOpen(false)}
            className="absolute inset-0 bg-black/60 backdrop-blur-sm"
          />
          <aside className="animate-drawer-in absolute inset-y-0 left-0 flex w-64 flex-col border-r border-obsidian-border bg-obsidian-surface">
            <div className="flex h-14 items-center justify-between border-b border-obsidian-border/70 px-4">
              <Brand />
              <button
                type="button"
                onClick={() => setDrawerOpen(false)}
                aria-label="Close navigation"
                className="flex h-7 w-7 items-center justify-center rounded-md border border-obsidian-border text-obsidian-white/65"
              >
                <X size={14} />
              </button>
            </div>
            {navContent}
          </aside>
        </div>
      )}
    </div>
  );
}
