import {
  Activity,
  FlaskConical,
  LayoutDashboard,
  Settings2,
  Terminal,
  Wallet,
  type LucideIcon,
} from 'lucide-react';

export interface AppNavItem {
  to: string;
  label: string;
  description: string;
  icon: LucideIcon;
}

/** Primary navigation, shared by the sidebar, the mobile drawer and the 404 page. */
export const APP_NAV: AppNavItem[] = [
  {
    to: '/dashboard',
    label: 'Dashboard',
    description: 'Live posture, PnL and open risk',
    icon: LayoutDashboard,
  },
  {
    to: '/terminal',
    label: 'Terminal',
    description: 'Orders, fills and operator controls',
    icon: Terminal,
  },
  {
    to: '/telemetry',
    label: 'Telemetry',
    description: 'Engine health and lifecycle',
    icon: Activity,
  },
  {
    to: '/strategy-lab',
    label: 'Strategy Lab',
    description: 'Strategy outcome statistics',
    icon: FlaskConical,
  },
  {
    to: '/portfolio',
    label: 'Portfolio',
    description: 'Positions, orders and reconciliation',
    icon: Wallet,
  },
  {
    to: '/settings',
    label: 'Settings',
    description: 'Profile, appearance and preferences',
    icon: Settings2,
  },
];

export const PUBLIC_NAV = [
  { to: '/', label: 'Home' },
  { to: '/docs', label: 'Docs' },
  { to: '/about', label: 'About' },
];

export function navItemFor(pathname: string): AppNavItem | undefined {
  return APP_NAV.find((item) => pathname === item.to || pathname.startsWith(`${item.to}/`));
}
