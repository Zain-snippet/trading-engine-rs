import type { ReactNode } from 'react';
import { useLocation } from 'react-router-dom';

/**
 * Animates each route change. `key` on the location makes React remount the
 * wrapper, which restarts the CSS entrance animation.
 */
export default function PageTransition({ children }: { children: ReactNode }) {
  const location = useLocation();
  return (
    <div key={location.pathname} className="animate-page-in">
      {children}
    </div>
  );
}
