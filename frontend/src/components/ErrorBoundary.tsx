import { Component, ReactNode } from 'react';
import { AlertCircle, RefreshCw } from 'lucide-react';

interface Props {
  children: ReactNode;
}

interface State {
  hasError: boolean;
  error?: Error;
}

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
        <div className="flex h-screen w-screen items-center justify-center bg-obsidian-surface text-obsidian-white">
          <div className="bento-card p-6 max-w-md text-center">
            <AlertCircle size={32} className="mx-auto mb-3 text-obsidian-copper" />
            <h2 className="text-lg font-sora font-bold mb-2">Something went wrong</h2>
            <p className="text-xs text-obsidian-white/60 font-mono mb-4 break-all">
              {this.state.error?.message}
            </p>
            <button
              onClick={() => window.location.reload()}
              className="px-4 py-2 rounded border border-obsidian-border text-xs font-bold text-obsidian-cyan hover:bg-obsidian-border/50 transition"
            >
              <RefreshCw size={14} className="inline-block mr-1" />
              Reload
            </button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}