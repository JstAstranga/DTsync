import React from 'react';

interface ErrorBoundaryState {
  hasError: boolean;
  errorMessage: string;
}

export class ErrorBoundary extends React.Component<
  { children: React.ReactNode },
  ErrorBoundaryState
> {
  constructor(props: { children: React.ReactNode }) {
    super(props);
    this.state = { hasError: false, errorMessage: '' };
  }

  static getDerivedStateFromError(error: unknown): ErrorBoundaryState {
    const msg =
      error instanceof Error
        ? error.message
        : typeof error === 'string'
          ? error
          : 'Erreur inattendue de rendu';
    return { hasError: true, errorMessage: msg };
  }

  componentDidCatch(error: unknown, info: React.ErrorInfo): void {
    console.error('[DTSync ErrorBoundary]', error, info.componentStack);
  }

  private handleReload = (): void => {
    window.location.reload();
  };

  private handleResetCacheAndReload = (): void => {
    try {
      window.localStorage.clear();
    } catch {
      // Ignore storage access restrictions
    }
    window.location.reload();
  };

  render(): React.ReactNode {
    if (!this.state.hasError) {
      return this.props.children;
    }

    return (
      <div
        role="alert"
        className="h-screen w-screen flex items-center justify-center p-6 bg-[var(--bg-base,#111214)] text-[var(--text-primary,#F2F3F5)]"
      >
        <div className="max-w-md w-full rounded-xl border border-[var(--border-subtle,rgba(255,255,255,0.1))] bg-[var(--bg-card,#17181B)] p-6 flex flex-col gap-4">
          <div className="flex flex-col gap-1">
            <h1 className="text-[16px] font-semibold">DTSync a rencontré une erreur d&apos;affichage</h1>
            <p className="text-[13px] text-[var(--text-secondary,#9CA3AF)] leading-relaxed">
              Vos fenêtres de jeu et votre tablette ne sont pas affectées. Rechargez l&apos;interface pour reprendre.
            </p>
          </div>
          {this.state.errorMessage && (
            <pre className="text-[12px] font-mono p-3 rounded-lg bg-[var(--bg-inset,#0D0E10)] text-[var(--status-err,#F87171)] overflow-x-auto whitespace-pre-wrap break-words">
              {this.state.errorMessage}
            </pre>
          )}
          <div className="flex items-center gap-3 pt-1">
            <button
              type="button"
              onClick={this.handleReload}
              className="flex-1 h-9 px-4 rounded-lg bg-[var(--cta-bg,#2CC990)] text-[var(--cta-text,#07130F)] text-[13px] font-semibold cursor-pointer"
            >
              Recharger l&apos;interface
            </button>
            <button
              type="button"
              onClick={this.handleResetCacheAndReload}
              className="h-9 px-4 rounded-lg border border-[var(--border-subtle,rgba(255,255,255,0.12))] text-[13px] text-[var(--text-secondary,#9CA3AF)] hover:text-[var(--text-primary,#F2F3F5)] cursor-pointer"
            >
              Vider le cache UI
            </button>
          </div>
        </div>
      </div>
    );
  }
}
