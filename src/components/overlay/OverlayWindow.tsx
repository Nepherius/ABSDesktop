import { getCurrentWindow } from '@tauri-apps/api/window';
import { ExternalLink, Ghost, GripVertical, Loader2, Pause, Play, X } from 'lucide-react';
import { useCallback, useState } from 'react';
import { seekTargetFromPointerRatio } from '../../domain/playbackDomain';
import { usePlayerActions } from '../../hooks/controllers/usePlayerActions';
import { useTauriEventBridge } from '../../hooks/useTauriEventBridge';
import { useAppStore } from '../../store/useAppStore';
import { computeProgressMetrics, formatTimestampHhMmSs } from '../../utils/formatters';
import { CoverImage } from '../common/CoverImage';
import { useOverlayLifecycle } from './useOverlayLifecycle';
import { useOverlayOrientation } from './useOverlayOrientation';

export function OverlayWindow() {
  useTauriEventBridge(true);
  useOverlayLifecycle();

  const libraryItemId = useAppStore((s) => s.playback.libraryItemId);
  const status = useAppStore((s) => s.playback.status);
  const title = useAppStore((s) => s.playback.title);
  const authorName = useAppStore((s) => s.playback.authorName);
  const currentChapterTitle = useAppStore((s) => s.playback.currentChapterTitle);
  const coverUrl = useAppStore((s) => s.playback.coverUrl);
  const currentTime = useAppStore((s) => s.playback.currentTime);
  const duration = useAppStore((s) => s.playback.duration);
  const chapters = useAppStore((s) => s.playback.chapters);
  const currentChapterIndex = useAppStore((s) => s.playback.currentChapterIndex);
  const currentChapterStart = useAppStore((s) => s.playback.currentChapterStart);
  const currentChapterEnd = useAppStore((s) => s.playback.currentChapterEnd);

  const progressMode = useAppStore((s) => s.settings.progressMode);
  const skipBackSec = useAppStore((s) => s.settings.skipBackSec);
  const skipForwardSec = useAppStore((s) => s.settings.skipForwardSec);
  const overlayOpacity = useAppStore((s) => s.settings.overlayOpacity);
  const overlayDimWhenInactive = useAppStore((s) => s.settings.overlayDimWhenInactive);
  const overlayIdleOpacity = useAppStore((s) => s.settings.overlayIdleOpacity);
  const overlayClickThrough = useAppStore((s) => s.settings.overlayClickThrough);
  const shortcutToggleGhost = useAppStore((s) => s.settings.shortcutToggleGhost);

  const { togglePlayPause, skipBackward, skipForward, seek, hideOverlay, focusMainWindow } =
    usePlayerActions();

  const [hovered, setHovered] = useState(false);

  const { overlayRootRef, isVerticalOverlay } = useOverlayOrientation(libraryItemId);

  const hasBook = Boolean(libraryItemId);
  const isPlaying = status === 'playing';
  const isLoading = status === 'loading';

  const metrics = computeProgressMetrics(
    {
      currentTime,
      duration,
      chapters,
      currentChapterIndex,
      currentChapterStart,
      currentChapterEnd,
    },
    progressMode
  );

  const timeProgressLabel = `${formatTimestampHhMmSs(metrics.elapsedSec)} / ${formatTimestampHhMmSs(metrics.totalSec)}`;

  const effectiveAlpha = overlayDimWhenInactive && !hovered ? overlayIdleOpacity : overlayOpacity;

  const handleStartDrag = useCallback(async () => {
    try {
      await getCurrentWindow().startDragging();
    } catch {
      // Ignore outside Tauri runtime
    }
  }, []);

  const handleScrubClick = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      if (!hasBook || metrics.maxGlobalSec <= metrics.minGlobalSec) return;
      const rect = e.currentTarget.getBoundingClientRect();
      if (rect.width <= 0) return;
      const ratio = (e.clientX - rect.left) / rect.width;
      const targetSec = seekTargetFromPointerRatio(
        ratio,
        metrics.minGlobalSec,
        metrics.maxGlobalSec
      );
      seek(targetSec);
    },
    [hasBook, metrics.maxGlobalSec, metrics.minGlobalSec, seek]
  );

  return (
    <div
      ref={overlayRootRef}
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      className="group box-border h-screen w-full overflow-hidden rounded-2xl backdrop-blur-md select-none transition-opacity duration-200"
      style={{
        backgroundColor: `rgba(var(--hud-bg-rgb), ${effectiveAlpha})`,
        border: '1px solid var(--hud-border-rgba)',
        opacity: overlayDimWhenInactive && !hovered ? 0.88 : 1,
      }}
    >
      {!hasBook ? (
        <div className="h-full w-full px-3 flex items-center justify-between gap-2 text-xs">
          <div
            data-tauri-drag-region
            onMouseDown={() => void handleStartDrag()}
            className="flex items-center gap-2 min-w-0 flex-1 cursor-move py-1"
          >
            <GripVertical className="w-3.5 h-3.5 text-muted shrink-0" />
            <span className="text-muted font-medium truncate">No audiobook playing</span>
          </div>

          <div className="flex items-center gap-1 shrink-0">
            <button
              type="button"
              onClick={focusMainWindow}
              className="p-1.5 rounded-lg text-muted hover:text-primary hover:bg-elevated/70 transition-colors"
              title="Open ABSDesktop"
            >
              <ExternalLink className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={hideOverlay}
              className="p-1.5 rounded-lg text-muted hover:text-primary hover:bg-elevated/70 transition-colors"
              title="Hide Overlay"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      ) : isVerticalOverlay ? (
        <div className="h-full w-full p-2.5 flex flex-col justify-between gap-2">
          <div className="flex items-center justify-between gap-1 shrink-0">
            <div
              data-tauri-drag-region
              onMouseDown={() => void handleStartDrag()}
              className="flex items-center gap-1 text-[11px] font-semibold tracking-wider text-muted cursor-move flex-1 py-0.5"
            >
              <GripVertical className="w-3.5 h-3.5 shrink-0" />
              <span className="truncate">ABS</span>
              {overlayClickThrough && (
                <span className="inline-flex items-center gap-0.5 px-1.5 py-0.5 rounded bg-accent-soft text-accent text-[9px] font-semibold">
                  <Ghost className="w-2.5 h-2.5" />
                  <span>{shortcutToggleGhost || 'Ghost'}</span>
                </span>
              )}
            </div>

            <button
              type="button"
              onClick={hideOverlay}
              className="p-1 rounded-lg text-muted hover:text-primary opacity-0 group-hover:opacity-100 transition-opacity"
              title="Hide Overlay"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>

          <div
            data-tauri-drag-region
            onMouseDown={() => void handleStartDrag()}
            className="flex-1 min-h-0 flex items-center justify-center cursor-move"
          >
            <div className="h-full max-h-36 aspect-square rounded-xl overflow-hidden shadow-md bg-elevated">
              <CoverImage src={coverUrl} title={title} compact className="w-full h-full" />
            </div>
          </div>

          <div className="space-y-1.5 shrink-0">
            <div className="min-w-0">
              <div className="text-xs font-semibold text-primary truncate" title={title}>
                {title}
              </div>
              <div className="flex items-baseline justify-between gap-2 mt-0.5">
                <span
                  className="text-[11px] text-muted truncate min-w-0"
                  title={currentChapterTitle ?? authorName}
                >
                  {currentChapterTitle ?? authorName}
                </span>
                <span className="text-[10px] font-medium text-secondary tabular-nums shrink-0">
                  {timeProgressLabel}
                </span>
              </div>
            </div>

            <div
              onClick={handleScrubClick}
              role="progressbar"
              aria-valuenow={Math.round(metrics.percent)}
              aria-valuemin={0}
              aria-valuemax={100}
              className="w-full h-1.5 rounded-full progress-track overflow-hidden cursor-pointer"
              title="Click to seek"
            >
              <div
                className="h-full bg-accent rounded-full transition-all duration-150"
                style={{ width: `${metrics.percent}%` }}
              />
            </div>

            <div className="flex items-center justify-between pt-0.5">
              <button
                type="button"
                onClick={skipBackward}
                className="px-2 py-1 rounded-lg text-[11px] font-semibold text-secondary hover:text-primary hover:bg-elevated/70 tabular-nums transition-colors"
                title={`Skip back ${skipBackSec}s`}
              >
                -{skipBackSec}s
              </button>

              <button
                type="button"
                onClick={togglePlayPause}
                aria-label={isPlaying ? 'Pause' : 'Play'}
                className="w-8 h-8 rounded-full bg-accent hover:bg-accent-hover text-accent-fg flex items-center justify-center shadow-sm transition-colors"
              >
                {isLoading ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : isPlaying ? (
                  <Pause className="w-3.5 h-3.5 fill-current" />
                ) : (
                  <Play className="w-3.5 h-3.5 fill-current ml-0.5" />
                )}
              </button>

              <button
                type="button"
                onClick={skipForward}
                className="px-2 py-1 rounded-lg text-[11px] font-semibold text-secondary hover:text-primary hover:bg-elevated/70 tabular-nums transition-colors"
                title={`Skip forward ${skipForwardSec}s`}
              >
                +{skipForwardSec}s
              </button>
            </div>
          </div>
        </div>
      ) : (
        <div className="h-full w-full px-2.5 flex items-center gap-2.5">
          <div
            data-tauri-drag-region
            onMouseDown={() => void handleStartDrag()}
            className="p-1 rounded-lg text-muted hover:text-secondary cursor-move shrink-0"
            title="Drag overlay"
          >
            <GripVertical className="w-3.5 h-3.5" />
          </div>

          <div
            data-tauri-drag-region
            onMouseDown={() => void handleStartDrag()}
            className="w-10 h-10 rounded-lg overflow-hidden shrink-0 bg-elevated shadow-sm cursor-move"
          >
            <CoverImage src={coverUrl} title={title} compact className="w-full h-full" />
          </div>

          <div className="min-w-0 flex-1 flex flex-col justify-center">
            <div className="flex items-center justify-between gap-2">
              <div className="text-xs font-semibold text-primary truncate leading-tight">
                {title}
              </div>
              {overlayClickThrough && (
                <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-accent-soft text-accent text-[9.5px] font-semibold shrink-0">
                  <Ghost className="w-2.5 h-2.5" />
                  <span>{shortcutToggleGhost || 'Ghost'}</span>
                </span>
              )}
            </div>
            <div className="flex items-baseline justify-between gap-2 leading-tight mt-0.5">
              <span
                className="text-[11px] text-muted truncate min-w-0"
                title={currentChapterTitle ?? authorName}
              >
                {currentChapterTitle ?? authorName}
              </span>
              <span className="text-[10.5px] font-medium text-secondary tabular-nums shrink-0">
                {timeProgressLabel}
              </span>
            </div>
            <div
              onClick={handleScrubClick}
              role="progressbar"
              aria-valuenow={Math.round(metrics.percent)}
              aria-valuemin={0}
              aria-valuemax={100}
              className="w-full h-1.5 rounded-full progress-track overflow-hidden mt-1.5 cursor-pointer"
              title="Click to seek"
            >
              <div
                className="h-full bg-accent rounded-full transition-all duration-150"
                style={{ width: `${metrics.percent}%` }}
              />
            </div>
          </div>

          <div className="flex items-center gap-1 shrink-0">
            <button
              type="button"
              onClick={skipBackward}
              className="px-1.5 py-1 rounded-lg text-[11px] font-semibold text-secondary hover:text-primary hover:bg-elevated/70 tabular-nums transition-colors"
              title={`Skip back ${skipBackSec}s`}
            >
              -{skipBackSec}
            </button>

            <button
              type="button"
              onClick={togglePlayPause}
              aria-label={isPlaying ? 'Pause' : 'Play'}
              className="w-8 h-8 rounded-full bg-accent hover:bg-accent-hover text-accent-fg flex items-center justify-center shadow-sm transition-colors"
            >
              {isLoading ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : isPlaying ? (
                <Pause className="w-3.5 h-3.5 fill-current" />
              ) : (
                <Play className="w-3.5 h-3.5 fill-current ml-0.5" />
              )}
            </button>

            <button
              type="button"
              onClick={skipForward}
              className="px-1.5 py-1 rounded-lg text-[11px] font-semibold text-secondary hover:text-primary hover:bg-elevated/70 tabular-nums transition-colors"
              title={`Skip forward ${skipForwardSec}s`}
            >
              +{skipForwardSec}
            </button>

            <button
              type="button"
              onClick={hideOverlay}
              className="p-1 rounded-lg text-muted hover:text-primary opacity-0 group-hover:opacity-100 focus:opacity-100 transition-opacity"
              title="Hide Overlay"
              aria-label="Hide Overlay"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
