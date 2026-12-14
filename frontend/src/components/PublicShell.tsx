import { useState } from 'react';
import { Link, NavLink, Outlet } from 'react-router-dom';
import { ArrowRight, Menu, Search, X } from 'lucide-react';
import Brand from '@/components/Brand';
import SiteFooter from '@/components/SiteFooter';
import SkipLink from '@/components/SkipLink';
import ThemeToggle from '@/components/ThemeToggle';
import { useAuth } from '@/context/auth';
import { PUBLIC_NAV } from '@/lib/navigation';
import { cn } from '@/lib/cn';

/** Header + footer shared by the public marketing, docs and about pages. */
export default function PublicShell() {
  const { user, authRequired } = useAuth();
  const [open, setOpen] = useState(false);

  const primaryTo = authRequired && !user ? '/login' : '/dashboard';
  const primaryLabel = authRequired && !user ? 'Sign in' : 'Open dashboard';

  return (
    <div className="flex min-h-screen flex-col bg-obsidian-black text-obsidian-white">
      <SkipLink />
      <header className="sticky top-0 z-30 border-b border-obsidian-border/70 bg-obsidian-black/80 backdrop-blur">
        <div className="mx-auto flex h-16 max-w-7xl items-center justify-between gap-4 px-4 sm:px-6 lg:px-8">
          <div className="flex items-center gap-3">
            <ThemeToggle />
            <Brand />
          </div>

          <nav className="hidden items-center gap-1 text-sm font-medium md:flex">
            {PUBLIC_NAV.map((item) => (
              <NavLink
                key={item.to}
                to={item.to}
                className={({ isActive }) =>
                  cn(
                    'rounded px-3 py-2 transition-colors hover:bg-obsidian-border/40 hover:text-obsidian-white',
                    isActive ? 'text-obsidian-copper' : 'text-obsidian-white/65',
                  )
                }
              >
                {item.label}
              </NavLink>
            ))}
          </nav>

          <div className="hidden items-center gap-2 md:flex">
            <button
              type="button"
              onClick={() => window.dispatchEvent(new Event('trading-engine:open-palette'))}
              aria-label="Search commands (⌘K)"
              title="Search commands (Ctrl/⌘ + K)"
              className="flex h-8 items-center gap-1.5 rounded-md border border-obsidian-border px-2 text-obsidian-white/65 transition-colors hover:border-obsidian-copper/60 hover:text-obsidian-copper"
            >
              <Search size={13} />
              <kbd aria-hidden="true" className="text-[9px] font-bold">
                ⌘K
              </kbd>
            </button>
            <Link
              to={primaryTo}
              className="group inline-flex items-center gap-1.5 rounded-md bg-obsidian-copper px-3.5 py-2 text-xs font-bold text-obsidian-black transition-all duration-200 hover:shadow-glow-copper active:scale-[0.98]"
            >
              {user ? (user.name?.split(' ')[0] ?? 'Dashboard') : primaryLabel}
              <ArrowRight size={13} className="transition-transform group-hover:translate-x-0.5" />
            </Link>
          </div>

          <button
            type="button"
            onClick={() => setOpen((value) => !value)}
            aria-expanded={open}
            aria-label={open ? 'Close menu' : 'Open menu'}
            className="flex h-9 w-9 items-center justify-center rounded-md border border-obsidian-border text-obsidian-white/70 md:hidden"
          >
            {open ? <X size={16} /> : <Menu size={16} />}
          </button>
        </div>

        {open && (
          <div className="animate-pop-in border-t border-obsidian-border/70 bg-obsidian-black/95 px-4 pb-4 pt-2 md:hidden">
            <nav className="flex flex-col">
              {PUBLIC_NAV.map((item) => (
                <Link
                  key={item.to}
                  to={item.to}
                  onClick={() => setOpen(false)}
                  className="rounded px-2 py-2 text-sm text-obsidian-white/70 hover:bg-obsidian-border/40 hover:text-obsidian-white"
                >
                  {item.label}
                </Link>
              ))}
              <Link
                to={primaryTo}
                onClick={() => setOpen(false)}
                className="mt-2 flex items-center justify-center gap-2 rounded-md bg-obsidian-copper px-3 py-2 text-xs font-bold text-obsidian-black"
              >
                {primaryLabel} <ArrowRight size={13} />
              </Link>
            </nav>
          </div>
        )}
      </header>

      <main id="main" className="flex-1">
        <Outlet />
      </main>

      <SiteFooter />
    </div>
  );
}
