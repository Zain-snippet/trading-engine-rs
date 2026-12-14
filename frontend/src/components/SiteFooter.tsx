import { Link } from 'react-router-dom';
import { Github, ShieldCheck } from 'lucide-react';
import Brand from '@/components/Brand';
import { APP_NAV } from '@/lib/navigation';

const GITHUB_URL = 'https://github.com/Zain-snippet/trading-engine-rs';

/** Shared footer for the public pages and the authenticated app shell. */
export default function SiteFooter({ variant = 'public' }: { variant?: 'public' | 'app' }) {
  return (
    <footer
      className={
        variant === 'app'
          ? 'mt-10 border-t border-obsidian-border/70 py-5'
          : 'border-t border-obsidian-border/70 bg-obsidian-black/40'
      }
    >
      <div className="mx-auto flex max-w-7xl flex-col gap-4 px-4 sm:px-6 lg:px-8">
        <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
          <div className="flex items-center gap-3">
            <Brand compact />
            <span className="text-[11px] text-obsidian-white/40">
              rule-based execution · spot testnet
            </span>
          </div>
          <nav className="flex flex-wrap items-center gap-x-5 gap-y-2 text-[11px] font-medium text-obsidian-white/50">
            <Link to="/docs" className="transition-colors hover:text-obsidian-copper">
              Documentation
            </Link>
            <Link to="/about" className="transition-colors hover:text-obsidian-copper">
              About
            </Link>
            <Link to="/dashboard" className="transition-colors hover:text-obsidian-copper">
              Dashboard
            </Link>
            <a
              href={GITHUB_URL}
              target="_blank"
              rel="noreferrer"
              className="flex items-center gap-1 transition-colors hover:text-obsidian-copper"
            >
              <Github size={12} /> Source
            </a>
          </nav>
        </div>
        <div className="flex flex-col gap-2 border-t border-obsidian-border/40 pt-3 text-[10px] text-obsidian-white/35 sm:flex-row sm:items-center sm:justify-between">
          <span>
            © {new Date().getFullYear()} TradingEngine · MIT licensed · not financial advice
          </span>
          <span className="flex items-center gap-1.5">
            <ShieldCheck size={11} /> commands require the server-side bearer token
          </span>
        </div>
        {variant === 'public' && (
          <div className="flex flex-wrap gap-x-4 gap-y-1 text-[10px] text-obsidian-white/25">
            {APP_NAV.map((item) => (
              <Link key={item.to} to={item.to} className="hover:text-obsidian-white/50">
                {item.label}
              </Link>
            ))}
          </div>
        )}
      </div>
    </footer>
  );
}
