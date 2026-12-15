import { Component, ReactNode } from 'react';
import { AlertCircle, RefreshCw } from 'lucide-react';

interface Props {
  children: ReactNode;
}

interface State {
  hasError: boolean;
  error?: Error;
}

/**
 * Last-resort crash screen. It renders outside the router and theme provider, so
 * it only uses the default palette and plain anchors.
 */
export class ErrorBoundary extends Component<Props, State> {
  constructor(props: Props) {
    super(props);
    this.state = { hasError: false };
  }

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error };
  }

  override componentDidCatch(error: Error, errorInfo: unknown) {
    console.error('React error boundary caught:', error, errorInfo);
  }

  override render() {
    if (this.state.hasError) {
      return (
        <div className="flex min-h-screen w-full items-center justify-center bg-obsidian-surface px-4 text-obsidian-white">
          <div className="bento-card max-w-md p-6 text-center">
            <AlertCircle size={32} className="mx-auto mb-3 text-obsidian-copper" />
            <h2 className="mb-2 text-lg font-bold">Something went wrong</h2>
            <p className="mb-1 text-xs leading-relaxed text-obsidian-white/65">
              The dashboard hit a rendering error. The engine keeps running — this is a UI fault only.
            </p>
            <p className="mono mb-4 break-all rounded border border-obsidian-border/60 bg-obsidian-surface/60 p-2 text-[10px] text-obsidian-white/65">
              {this.state.error?.message ?? 'unknown error'}
            </p>
            <div className="flex flex-wrap justify-center gap-2">
              <button
                type="button"
                onClick={() => window.location.reload()}
                className="btn-primary"
              >
                <RefreshCw size={13} /> Reload
              </button>
              <a href={`${import.meta.env.BASE_URL}dashboard`} className="btn-secondary">
                Back to dashboard
              </a>
            </div>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}
