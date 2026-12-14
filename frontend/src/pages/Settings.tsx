import { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import {
  BadgeCheck,
  BellRing,
  KeyRound,
  Laptop,
  LogOut,
  Monitor,
  Moon,
  Palette,
  Save,
  ShieldCheck,
  Sparkles,
  Sun,
  UserRound,
} from 'lucide-react';
import Toggle from '@/components/ui/Toggle';
import { PageSkeleton } from '@/components/ui/Skeleton';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { useAuth } from '@/context/auth';
import { usePreferences } from '@/context/preferences';
import { useToast } from '@/context/toast';
import { useTheme } from '@/context/theme';
import { cn } from '@/lib/cn';

const THEMES = [
  { id: 'dark' as const, label: 'Obsidian', description: 'Default dark console', Icon: Moon, swatch: '#0E1013' },
  { id: 'light' as const, label: 'Paper', description: 'High-contrast light mode', Icon: Sun, swatch: '#F8FAFC' },
];

export default function Settings() {
  useDocumentTitle('Settings');
  const { user, logout, refresh, authRequired } = useAuth();
  const { settings, identity, loading, saving, error, save } = usePreferences();
  const { theme, setTheme } = useTheme();
  const { toast } = useToast();

  const [name, setName] = useState('');
  const [nameTouched, setNameTouched] = useState(false);

  useEffect(() => {
    if (!nameTouched) {
      setName(settings.display_name ?? '');
    }
  }, [settings.display_name, nameTouched]);

  if (loading && !identity) {
    return <PageSkeleton />;
  }

  const displayName =
    settings.display_name?.trim() || user?.name?.trim() || user?.email?.split('@')[0] || 'Local operator';
  const initials = displayName.slice(0, 2).toUpperCase();
  const providerLabel = user?.provider
    ? user.provider.charAt(0).toUpperCase() + user.provider.slice(1)
    : identity?.local
      ? 'Local operator'
      : 'Signed out';
  const expires = user?.expires_at_ms ? new Date(user.expires_at_ms) : null;

  const persistName = async () => {
    const result = await save({ display_name: name.trim() ? name.trim() : null });
    setNameTouched(false);
    if (result.ok) {
      toast({ tone: 'success', title: 'Profile updated', description: 'Display name saved.' });
    } else {
      toast({ tone: 'error', title: 'Could not save name', description: result.message });
    }
  };

  const toggle = async (key: 'notify_protection' | 'compact_tables' | 'reduce_motion', value: boolean) => {
    const result = await save({ [key]: value });
    if (!result.ok) {
      toast({ tone: 'error', title: 'Preference not saved', description: result.message });
    }
  };

  if (error && authRequired && !user) {
    return (
      <div className="mx-auto max-w-lg">
        <div className="bento-card p-6 text-center">
          <KeyRound size={26} className="mx-auto mb-2 text-obsidian-copper" />
          <h1 className="text-lg font-bold">Sign in to manage settings</h1>
          <p className="mx-auto mt-1 max-w-sm text-xs leading-relaxed text-obsidian-white/50">
            This deployment requires OAuth. Your display name and preferences are stored per identity,
            so they need a signed-in session.
          </p>
          <Link to="/login" className="btn-primary mt-4">
            Go to sign in
          </Link>
        </div>
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-4xl space-y-5">
      <div>
        <h1 className="text-xl font-bold tracking-tight sm:text-2xl">Settings</h1>
        <p className="mt-0.5 text-xs text-obsidian-white/45">
          Profile, appearance and dashboard preferences. Preferences are persisted by the API, not just
          this browser.
        </p>
      </div>

      {error && (
        <div className="rounded-md border border-obsidian-copper/40 bg-obsidian-copper/10 px-3 py-2 text-[11px] text-obsidian-copper">
          {error}
        </div>
      )}

      <section className="bento-card p-5">
        <div className="flex items-center gap-2">
          <UserRound size={15} className="text-obsidian-cyan" />
          <h2 className="text-sm font-bold">Profile</h2>
          {identity?.local && (
            <span className="pill border-obsidian-border text-obsidian-white/45">local mode</span>
          )}
        </div>

        <div className="mt-4 flex flex-col gap-5 sm:flex-row sm:items-start">
          <div className="flex items-center gap-3">
            {user?.picture ? (
              <img
                src={user.picture}
                alt=""
                referrerPolicy="no-referrer"
                className="h-14 w-14 rounded-full object-cover ring-2 ring-obsidian-cyan/30"
              />
            ) : (
              <span className="flex h-14 w-14 items-center justify-center rounded-full bg-obsidian-cyan/15 text-lg font-bold text-obsidian-cyan ring-2 ring-obsidian-cyan/20">
                {initials}
              </span>
            )}
            <div>
              <div className="flex items-center gap-1.5 text-sm font-semibold">
                {displayName}
                {user && <BadgeCheck size={13} className="text-obsidian-cyan" />}
              </div>
              <div className="text-[11px] text-obsidian-white/45">{providerLabel}</div>
              <div className="mt-0.5 text-[10px] text-obsidian-white/30">
                {user?.email ?? identity?.subject ?? 'no session'}
              </div>
            </div>
          </div>

          <form
            className="flex-1"
            onSubmit={(event) => {
              event.preventDefault();
              void persistName();
            }}
          >
            <label htmlFor="display-name" className="text-[10px] font-semibold uppercase tracking-wider text-obsidian-white/40">
              Display name
            </label>
            <div className="mt-1 flex gap-2">
              <input
                id="display-name"
                value={name}
                maxLength={48}
                placeholder={user?.name ?? 'Local operator'}
                onChange={(event) => {
                  setName(event.target.value);
                  setNameTouched(true);
                }}
                className="input flex-1"
              />
              <button
                type="submit"
                disabled={saving || !nameTouched}
                className="btn-primary shrink-0 disabled:opacity-40"
              >
                <Save size={13} /> Save
              </button>
            </div>
            <p className="mt-1.5 text-[10px] text-obsidian-white/30">
              Shows in the sidebar and header. Leave empty to fall back to your OAuth profile name.
            </p>
          </form>
        </div>
      </section>

      <section className="bento-card p-5">
        <div className="flex items-center gap-2">
          <Palette size={15} className="text-obsidian-copper" />
          <h2 className="text-sm font-bold">Appearance</h2>
        </div>
        <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
          {THEMES.map((option) => {
            const active = theme === option.id;
            return (
              <button
                key={option.id}
                type="button"
                onClick={() => setTheme(option.id)}
                aria-pressed={active}
                className={cn(
                  'group relative overflow-hidden rounded-lg border p-3 text-left transition-all duration-200',
                  active
                    ? 'border-obsidian-copper/70 bg-obsidian-surface/70 shadow-glow-copper'
                    : 'border-obsidian-border bg-obsidian-surface/40 hover:border-obsidian-cyan/50',
                )}
              >
                <div className="flex items-center justify-between">
                  <span className="flex items-center gap-2 text-xs font-semibold">
                    <option.Icon size={14} className={active ? 'text-obsidian-copper' : 'text-obsidian-white/50'} />
                    {option.label}
                  </span>
                  {active && (
                    <span className="pill border-obsidian-copper/50 text-obsidian-copper">active</span>
                  )}
                </div>
                <p className="mt-0.5 text-[10px] text-obsidian-white/40">{option.description}</p>
                <div className="mt-2 flex gap-1">
                  <span className="h-6 flex-1 rounded" style={{ background: option.swatch }} />
                  <span className="h-6 w-8 rounded bg-obsidian-cyan/70" />
                  <span className="h-6 w-8 rounded bg-obsidian-copper/70" />
                </div>
              </button>
            );
          })}
        </div>
        <p className="mt-3 flex items-center gap-1.5 text-[10px] text-obsidian-white/30">
          <Monitor size={11} /> The choice is stored in this browser and recolors every page instantly.
        </p>
      </section>

      <section className="bento-card p-5">
        <div className="flex items-center gap-2">
          <Sparkles size={15} className="text-obsidian-cyan" />
          <h2 className="text-sm font-bold">Preferences</h2>
          {saving && <span className="text-[10px] text-obsidian-white/35">saving…</span>}
        </div>
        <div className="mt-3 space-y-2">
          <Toggle
            checked={settings.notify_protection}
            onChange={(next) => void toggle('notify_protection', next)}
            label="Protection warnings"
            description="Raise a notification when positions lose exchange-native protection."
            disabled={saving}
          />
          <Toggle
            checked={settings.compact_tables}
            onChange={(next) => void toggle('compact_tables', next)}
            label="Compact tables"
            description="Tighter rows so more positions and orders fit on screen."
            disabled={saving}
          />
          <Toggle
            checked={settings.reduce_motion}
            onChange={(next) => void toggle('reduce_motion', next)}
            label="Reduce motion"
            description="Disable entrance animations and animated counters on every page."
            disabled={saving}
          />
        </div>
        <div className="mt-3 flex items-start gap-2 rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 px-3 py-2 text-[10px] leading-relaxed text-obsidian-white/40">
          <BellRing size={12} className="mt-0.5 shrink-0" />
          Preferences are stored on the server under your identity, so they follow the operator rather
          than the browser. Local operator mode stores them under <code>local:operator</code>.
        </div>
      </section>

      <section className="bento-card p-5">
        <div className="flex items-center gap-2">
          <ShieldCheck size={15} className="text-obsidian-copper" />
          <h2 className="text-sm font-bold">Session & security</h2>
        </div>
        <dl className="mt-3 grid grid-cols-1 gap-2 text-[11px] sm:grid-cols-2">
          <div className="rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 px-3 py-2">
            <dt className="text-[9px] uppercase tracking-wider text-obsidian-white/35">Provider</dt>
            <dd className="mt-0.5 text-obsidian-white/75">{providerLabel}</dd>
          </div>
          <div className="rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 px-3 py-2">
            <dt className="text-[9px] uppercase tracking-wider text-obsidian-white/35">Session expires</dt>
            <dd className="mt-0.5 text-obsidian-white/75">
              {expires ? expires.toLocaleString() : 'no OAuth session'}
            </dd>
          </div>
          <div className="rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 px-3 py-2">
            <dt className="text-[9px] uppercase tracking-wider text-obsidian-white/35">Identity key</dt>
            <dd className="mt-0.5 truncate font-mono text-obsidian-white/60">
              {identity?.subject ?? '—'}
            </dd>
          </div>
          <div className="rounded-md border border-obsidian-border/60 bg-obsidian-surface/40 px-3 py-2">
            <dt className="text-[9px] uppercase tracking-wider text-obsidian-white/35">Command auth</dt>
            <dd className="mt-0.5 text-obsidian-white/60">
              separate bearer token (server-side)
            </dd>
          </div>
        </dl>
        <div className="mt-3 flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void refresh()}
            className="btn-secondary"
            disabled={!user}
          >
            <Laptop size={13} /> Refresh session
          </button>
          {user ? (
            <button
              type="button"
              onClick={() => void logout()}
              className="btn border border-red-500/40 text-red-300 hover:bg-red-500/10"
            >
              <LogOut size={13} /> Sign out
            </button>
          ) : (
            <Link to="/login" className="btn-secondary">
              <KeyRound size={13} /> Sign in
            </Link>
          )}
        </div>
        <p className="mt-3 text-[10px] leading-relaxed text-obsidian-white/30">
          Signing in is an identity gate for this dashboard. It does not grant the command bearer token,
          and signing out revokes only this session.
        </p>
      </section>
    </div>
  );
}
