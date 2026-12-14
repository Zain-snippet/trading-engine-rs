/** @type {import('tailwindcss').Config} */
export default {
  darkMode: 'class',
  content: [
    './index.html',
    './src/**/*.{js,ts,jsx,tsx}',
  ],
  theme: {
    extend: {
      colors: {
        obsidian: {
          // Theme-aware tokens backed by CSS variables (see src/index.css).
          // `rgb(var(--token) / <alpha-value>)` keeps Tailwind opacity modifiers
          // like `bg-obsidian-black/50` working in both themes.
          black: 'rgb(var(--obsidian-black) / <alpha-value>)',
          surface: 'rgb(var(--obsidian-surface) / <alpha-value>)',
          container: 'rgb(var(--obsidian-container) / <alpha-value>)',
          border: 'rgb(var(--obsidian-border) / <alpha-value>)',
          copper: 'rgb(var(--obsidian-copper) / <alpha-value>)',
          cyan: 'rgb(var(--obsidian-cyan) / <alpha-value>)',
          white: 'rgb(var(--obsidian-white) / <alpha-value>)',
        },
      },
      fontFamily: {
        sans: ['"Sora"', 'sans-serif'],
        body: ['"Spline Sans"', 'sans-serif'],
        mono: ['"Source Code Pro"', 'monospace'],
      },
      fontSize: {
        'display-md': ['36px', { lineHeight: '40px', letterSpacing: '-0.5px' }],
        'headline-lg': ['24px', { lineHeight: '30px', letterSpacing: '-0.25px' }],
        'headline-md': ['18px', { lineHeight: '24px', letterSpacing: '-0.1px' }],
        'title-md': ['14px', { lineHeight: '20px', letterSpacing: '0.2px' }],
        'body-md': ['13px', { lineHeight: '18px' }],
        'body-sm': ['12px', { lineHeight: '16px', letterSpacing: '0.1px' }],
        'label-lg': ['13px', { lineHeight: '18px', letterSpacing: '0.4px', fontWeight: '600' }],
        'label-sm': ['11px', { lineHeight: '14px', letterSpacing: '0.6px', fontWeight: '600' }],
        'mono-lg': ['20px', { lineHeight: '26px', letterSpacing: '-0.2px', fontWeight: '600' }],
        'mono-md': ['13px', { lineHeight: '18px', fontWeight: '500' }],
        'mono-sm': ['11px', { lineHeight: '16px', letterSpacing: '0.2px', fontWeight: '500' }],
      },
      spacing: {
        'gutter-xs': '4px',
        'gutter-sm': '8px',
        'gutter-md': '12px',
        'page-margin': '12px',
        'gutter-lg': '16px',
        'gutter-xl': '24px',
        section: '32px',
      },
      borderRadius: {
        xs: '2px',
        sm: '4px',
        DEFAULT: '6px',
        md: '6px',
        lg: '8px',
        full: '9999px',
      },
      boxShadow: {
        'glow-copper': '0 0 24px -6px rgba(245, 158, 11, 0.55)',
        'glow-cyan': '0 0 24px -6px rgba(6, 182, 212, 0.55)',
        lift: '0 18px 36px -24px rgba(0, 0, 0, 0.65)',
      },
      transitionTimingFunction: {
        spring: 'cubic-bezier(0.34, 1.56, 0.64, 1)',
      },
      animation: {
        'header-pulse': 'headerPulse 3s linear infinite',
        'circuit-trace': 'circuitTrace 2s ease-in-out infinite',
        'odometer': 'odometer 0.4s ease-out',
        'fade-in': 'fadeIn 0.3s ease-out',
        'theme-pop': 'themePop 0.45s cubic-bezier(0.34, 1.56, 0.64, 1)',
        'page-in': 'pageIn 0.45s cubic-bezier(0.22, 1, 0.36, 1) both',
        'pop-in': 'popIn 0.35s cubic-bezier(0.34, 1.56, 0.64, 1) both',
        'float': 'float 7s ease-in-out infinite',
        'drift': 'drift 18s ease-in-out infinite alternate',
        'shimmer': 'shimmer 1.6s linear infinite',
        'toast-in': 'toastIn 0.35s cubic-bezier(0.22, 1, 0.36, 1) both',
        'drawer-in': 'drawerIn 0.3s cubic-bezier(0.22, 1, 0.36, 1) both',
        'fade-in-up': 'fadeInUp 0.6s cubic-bezier(0.22, 1, 0.36, 1) both',
        'ping-slow': 'pingSlow 2.4s cubic-bezier(0, 0, 0.2, 1) infinite',
        'gradient-pan': 'gradientPan 12s ease infinite',
      },
      keyframes: {
        headerPulse: {
          '0%': { transform: 'translateX(-100%)' },
          '100%': { transform: 'translateX(100%)' },
        },
        circuitTrace: {
          '0%, 100%': { strokeDashoffset: '1000' },
          '50%': { strokeDashoffset: '0' },
        },
        odometer: {
          '0%': { transform: 'translateY(100%)', opacity: '0' },
          '100%': { transform: 'translateY(0)', opacity: '1' },
        },
        fadeIn: {
          '0%': { opacity: '0' },
          '100%': { opacity: '1' },
        },
        themePop: {
          '0%': { transform: 'scale(0.4) rotate(-90deg)', opacity: '0' },
          '60%': { transform: 'scale(1.15) rotate(8deg)', opacity: '1' },
          '100%': { transform: 'scale(1) rotate(0deg)', opacity: '1' },
        },
        pageIn: {
          '0%': { opacity: '0', transform: 'translateY(10px) scale(0.995)', filter: 'blur(2px)' },
          '100%': { opacity: '1', transform: 'translateY(0) scale(1)', filter: 'blur(0)' },
        },
        popIn: {
          '0%': { opacity: '0', transform: 'scale(0.94)' },
          '100%': { opacity: '1', transform: 'scale(1)' },
        },
        float: {
          '0%, 100%': { transform: 'translateY(0)' },
          '50%': { transform: 'translateY(-10px)' },
        },
        drift: {
          '0%': { transform: 'translate3d(-2%, 0, 0) scale(1)' },
          '100%': { transform: 'translate3d(2%, -2%, 0) scale(1.08)' },
        },
        shimmer: {
          '0%': { backgroundPosition: '-500px 0' },
          '100%': { backgroundPosition: '500px 0' },
        },
        toastIn: {
          '0%': { opacity: '0', transform: 'translateY(12px) scale(0.97)' },
          '100%': { opacity: '1', transform: 'translateY(0) scale(1)' },
        },
        drawerIn: {
          '0%': { opacity: '0', transform: 'translateX(-100%)' },
          '100%': { opacity: '1', transform: 'translateX(0)' },
        },
        fadeInUp: {
          '0%': { opacity: '0', transform: 'translateY(18px)' },
          '100%': { opacity: '1', transform: 'translateY(0)' },
        },
        pingSlow: {
          '0%': { transform: 'scale(1)', opacity: '0.7' },
          '80%, 100%': { transform: 'scale(2.4)', opacity: '0' },
        },
        gradientPan: {
          '0%, 100%': { backgroundPosition: '0% 50%' },
          '50%': { backgroundPosition: '100% 50%' },
        },
      },
    },
  },
  plugins: [],
}
