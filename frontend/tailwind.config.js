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
          surface: '#0E1013',
          container: '#15181E',
          border: '#262B36',
          copper: '#F59E0B',
          cyan: '#06B6D4',
          white: '#F3F4F6',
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
      animation: {
        'header-pulse': 'headerPulse 3s linear infinite',
        'circuit-trace': 'circuitTrace 2s ease-in-out infinite',
        'odometer': 'odometer 0.4s ease-out',
        'fade-in': 'fadeIn 0.3s ease-out',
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
      },
    },
  },
  plugins: [],
}