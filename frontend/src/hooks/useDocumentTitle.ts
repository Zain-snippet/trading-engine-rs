import { useEffect } from 'react';

const SUFFIX = 'TradingEngine';

/** Keeps the document title in sync with the active page. */
export function useDocumentTitle(title: string): void {
  useEffect(() => {
    const previous = document.title;
    document.title = `${title} · ${SUFFIX}`;
    return () => {
      document.title = previous;
    };
  }, [title]);
}
