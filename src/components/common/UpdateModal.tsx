import { Download, RefreshCw, X } from 'lucide-react';
import type { UpdateInstallStatus } from '../../hooks/controllers/useAppUpdater';

interface UpdateModalProps {
  readonly currentVersion: string;
  readonly version: string;
  readonly notes?: string;
  readonly hasActivePlayback: boolean;
  readonly status: UpdateInstallStatus;
  readonly progress: number | null;
  readonly error?: string;
  readonly onInstall: () => void;
  readonly onClose: () => void;
}

export function UpdateModal({
  currentVersion,
  version,
  notes,
  hasActivePlayback,
  status,
  progress,
  error,
  onInstall,
  onClose,
}: UpdateModalProps) {
  const isBusy = status === 'downloading' || status === 'installing';

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="abs-update-modal-title"
      className="fixed inset-0 z-[90] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
    >
      <div className="w-full max-w-lg rounded-2xl border border-border-subtle bg-card p-6 shadow-2xl space-y-4">
        <div className="flex items-start justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="rounded-xl bg-accent-soft p-2.5 text-accent">
              <Download className="h-5 w-5" />
            </div>
            <div>
              <h2 id="abs-update-modal-title" className="text-base font-bold text-primary">
                ABSDesktop update available
              </h2>
              <p className="mt-0.5 text-xs text-muted font-medium tabular-nums">
                Version {currentVersion} → {version}
              </p>
            </div>
          </div>

          {!isBusy && (
            <button
              type="button"
              onClick={onClose}
              className="p-1 rounded-lg text-muted hover:text-primary hover:bg-elevated transition-colors"
              title="Update later"
              aria-label="Update later"
            >
              <X className="h-4 w-4" />
            </button>
          )}
        </div>

        {notes && (
          <div className="max-h-44 overflow-y-auto whitespace-pre-wrap rounded-xl border border-border-subtle bg-elevated p-3.5 text-xs text-secondary leading-relaxed">
            {notes}
          </div>
        )}

        {hasActivePlayback && status === 'prompt' && (
          <p className="rounded-xl border border-amber-500/35 bg-amber-500/10 p-3 text-xs text-amber-300 leading-relaxed">
            An audiobook is currently playing. ABSDesktop will pause and sync your playback position
            before restarting to finish installing the update.
          </p>
        )}

        {status === 'error' && (
          <p className="rounded-xl border border-red-500/35 bg-red-500/10 p-3 text-xs text-red-300 leading-relaxed">
            The update could not be installed. {error}
          </p>
        )}

        {isBusy && (
          <div className="space-y-2">
            <div className="flex items-center justify-between text-xs text-secondary font-medium">
              <span>{status === 'installing' ? 'Installing update…' : 'Downloading update…'}</span>
              {progress !== null && <span className="tabular-nums">{progress}%</span>}
            </div>
            <div className="h-2 overflow-hidden rounded-full progress-track">
              <div
                className={`h-full rounded-full bg-accent transition-all ${
                  progress === null ? 'w-1/3 animate-pulse' : ''
                }`}
                style={progress === null ? undefined : { width: `${progress}%` }}
              />
            </div>
          </div>
        )}

        <div className="flex items-center gap-3 pt-1">
          {!isBusy && (
            <button
              type="button"
              onClick={onClose}
              className="flex-1 h-9 px-4 rounded-xl bg-elevated hover:bg-border-subtle border border-border-subtle text-xs font-semibold text-secondary hover:text-primary transition-colors"
            >
              Later
            </button>
          )}
          <button
            type="button"
            onClick={onInstall}
            disabled={isBusy}
            className="flex-1 h-9 px-4 rounded-xl bg-accent hover:opacity-90 text-accent-fg text-xs font-semibold inline-flex items-center justify-center gap-2 transition-opacity disabled:cursor-wait disabled:opacity-70"
          >
            {isBusy ? (
              <>
                <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                <span>{status === 'installing' ? 'Installing' : 'Downloading'}</span>
              </>
            ) : status === 'error' ? (
              <span>Retry</span>
            ) : (
              <span>Install and restart</span>
            )}
          </button>
        </div>
      </div>
    </div>
  );
}
