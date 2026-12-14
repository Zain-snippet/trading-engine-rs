import { Link } from 'react-router-dom';
import { ArrowLeft, Compass, Home } from 'lucide-react';
import { useDocumentTitle } from '@/hooks/useDocumentTitle';
import { APP_NAV } from '@/lib/navigation';

export default function NotFound() {
  useDocumentTitle('Page not found');

  return (
    <div className="relative flex min-h-[70vh] items-center justify-center overflow-hidden px-4">
      <div className="aurora pointer-events-none absolute inset-0 opacity-60" />
      <div className="surface-grid pointer-events-none absolute inset-0 opacity-40" />
      <div className="relative w-full max-w-lg text-center">
        <div className="mono animate-pop-in text-[96px] font-bold leading-none tracking-tighter text-obsidian-white/10">
          404
        </div>
        <div className="bento-card -mt-6 p-6">
          <Compass size={24} className="mx-auto mb-2 text-obsidian-copper" />
          <h1 className="text-lg font-bold">This route is not in the snapshot</h1>
          <p className="mx-auto mt-1 max-w-sm text-xs leading-relaxed text-obsidian-white/50">
            The page may have moved, or the link may be stale. Everything below is still reachable.
          </p>
          <div className="mt-4 flex flex-wrap justify-center gap-2">
            <Link to="/" className="btn-primary">
              <Home size={13} /> Home
            </Link>
            <button type="button" onClick={() => window.history.back()} className="btn-secondary">
              <ArrowLeft size={13} /> Go back
            </button>
          </div>
          <div className="mt-5 flex flex-wrap justify-center gap-x-4 gap-y-1.5 border-t border-obsidian-border/60 pt-4 text-[11px]">
            {APP_NAV.map((item) => (
              <Link
                key={item.to}
                to={item.to}
                className="text-obsidian-white/45 transition-colors hover:text-obsidian-copper"
              >
                {item.label}
              </Link>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
