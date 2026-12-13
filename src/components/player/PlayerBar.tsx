import {
  Loader2,
  Moon,
  Pause,
  PictureInPicture2,
  Play,
  RotateCcw,
  RotateCw,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { memo, useCallback, useEffect, useRef, useState } from 'react';
import { formatSpeedLabel } from '../../domain/playbackDomain';
import { usePlayerActions } from '../../hooks/controllers/usePlayerActions';
import { useDismissablePopover } from '../../hooks/useDismissablePopover';
import { useAppStore } from '../../store/useAppStore';
import { computeProgressMetrics, formatTimestamp } from '../../utils/formatters';
import { CoverImage } from '../common/CoverImage';
import { SliderBar } from '../common/SliderBar';

const SPEED_PRESETS = [0.75, 1.0, 1.15, 1.25, 1.5, 1.75, 2.0, 2.5];

const SLEEP_OPTIONS = [
  { label: 'Off', spec: { mode: 'off' as const } },
  { label: '15 minutes', spec: { mode: 'minutes' as const, minutes: 15 } },
  { label: '30 minutes', spec: { mode: 'minutes' as const, minutes: 30 } },
  { label: '45 minutes', spec: { mode: 'minutes' as const, minutes: 45 } },
  { label: '60 minutes', spec: { mode: 'minutes' as const, minutes: 60 } },
  { label: 'End of chapter', spec: { mode: 'end_of_chapter' as const } },
];

/// Left zone: isolated from 4 Hz `currentTime` ticks; only re-renders when track/chapter title changes.
const PlayerTrackInfo = memo(function PlayerTrackInfo() {
  const libraryItemId = useAppStore((s) => s.playback.libraryItemId);
  const title = useAppStore((s) => s.playback.title);
  const authorName = useAppStore((s) => s.playback.authorName);
  const chapterTitle = useAppStore((s) => s.playback.currentChapterTitle);
  const coverUrl = useAppStore((s) => s.playback.coverUrl);
  const error = useAppStore((s) => s.playback.error);
  const openBookDetail = useAppStore((s) => s.openBookDetail);

  if (!libraryItemId) {
    return (
      <div className="flex items-center min-w-0 text-xs text-muted">
        Select an audiobook to start listening
      </div>
    );
  }

  return (
    <div className="flex items-center gap-3 min-w-0">
      <button
        type="button"
        onClick={() => openBookDetail(libraryItemId)}
        className="w-12 h-12 rounded-xl overflow-hidden shrink-0 bg-elevated border border-border-subtle hover:border-accent transition-colors shadow-sm"
        title="Open book details"
      >
        <CoverImage src={coverUrl} title={title} compact className="w-full h-full" />
      </button>

      <div className="min-w-0">
        <button
          type="button"
          onClick={() => openBookDetail(libraryItemId)}
          className="block max-w-full text-sm font-semibold text-primary hover:text-accent truncate text-left transition-colors"
          title={title}
        >
          {title}
        </button>
        <div className="text-xs text-muted truncate mt-0.5" title={chapterTitle ?? authorName}>
          {chapterTitle ? `${chapterTitle} · ${authorName}` : authorName}
        </div>
        {error && (
          <div className="text-[11px] text-red-400 truncate" title={error}>
            {error}
          </div>
        )}
      </div>
    </div>
  );
});

/// Transport buttons: isolated from 4 Hz `currentTime` ticks.
const PlayerTransportButtons = memo(function PlayerTransportButtons() {
  const hasBook = useAppStore((s) => Boolean(s.playback.libraryItemId));
  const status = useAppStore((s) => s.playback.status);
  const hasChapters = useAppStore((s) => s.playback.chapters.length > 0);
  const skipBackSec = useAppStore((s) => s.settings.skipBackSec);
  const skipForwardSec = useAppStore((s) => s.settings.skipForwardSec);

  const { prevChapter, skipBackward, togglePlayPause, skipForward, nextChapter } =
    usePlayerActions();

  const isPlaying = status === 'playing';
  const isLoading = status === 'loading';

  return (
    <div className="flex items-center gap-2">
      <button
        type="button"
        disabled={!hasBook}
        onClick={prevChapter}
        className="p-1.5 rounded-lg text-secondary hover:text-primary hover:bg-elevated disabled:opacity-35 transition-colors"
        title="Previous chapter"
        aria-label="Previous chapter"
      >
        <SkipBack className="w-4 h-4" />
      </button>

      <button
        type="button"
        disabled={!hasBook}
        onClick={skipBackward}
        className="inline-flex items-center gap-1 px-2 py-1 rounded-lg text-xs font-semibold text-secondary hover:text-primary hover:bg-elevated disabled:opacity-35 tabular-nums transition-colors"
        title={`Skip back ${skipBackSec}s`}
      >
        <RotateCcw className="w-3.5 h-3.5" />
        <span>{skipBackSec}</span>
      </button>

      <button
        type="button"
        disabled={!hasBook}
        onClick={togglePlayPause}
        aria-label={isPlaying ? 'Pause' : 'Play'}
        className="w-9 h-9 rounded-full bg-accent hover:bg-accent-hover disabled:opacity-40 text-accent-fg flex items-center justify-center shadow-sm transition-colors"
      >
        {isLoading ? (
          <Loader2 className="w-4 h-4 animate-spin" />
        ) : isPlaying ? (
          <Pause className="w-4 h-4 fill-current" />
        ) : (
          <Play className="w-4 h-4 fill-current ml-0.5" />
        )}
      </button>

      <button
        type="button"
        disabled={!hasBook}
        onClick={skipForward}
        className="inline-flex items-center gap-1 px-2 py-1 rounded-lg text-xs font-semibold text-secondary hover:text-primary hover:bg-elevated disabled:opacity-35 tabular-nums transition-colors"
        title={`Skip forward ${skipForwardSec}s`}
      >
        <span>{skipForwardSec}</span>
        <RotateCw className="w-3.5 h-3.5" />
      </button>

      <button
        type="button"
        disabled={!hasBook || !hasChapters}
        onClick={nextChapter}
        className="p-1.5 rounded-lg text-secondary hover:text-primary hover:bg-elevated disabled:opacity-35 transition-colors"
        title="Next chapter"
        aria-label="Next chapter"
      >
        <SkipForward className="w-4 h-4" />
      </button>
    </div>
  );
});

/// Dedicated scrub bar component: the ONLY center element re-rendering on 4 Hz position ticks.
const PlayerScrubBar = memo(function PlayerScrubBar() {
  const hasBook = useAppStore((s) => Boolean(s.playback.libraryItemId));
  const currentTime = useAppStore((s) => s.playback.currentTime);
  const duration = useAppStore((s) => s.playback.duration);
  const chapters = useAppStore((s) => s.playback.chapters);
  const currentChapterIndex = useAppStore((s) => s.playback.currentChapterIndex);
  const currentChapterStart = useAppStore((s) => s.playback.currentChapterStart);
  const currentChapterEnd = useAppStore((s) => s.playback.currentChapterEnd);
  const progressMode = useAppStore((s) => s.settings.progressMode);
  const toggleProgressMode = useAppStore((s) => s.toggleProgressMode);

  const { seek } = usePlayerActions();
  const [dragPreviewSec, setDragPreviewSec] = useState<number | null>(null);
  const dragValueRef = useRef<number | null>(null);

  const commitDrag = useCallback(() => {
    if (dragValueRef.current !== null) {
      seek(dragValueRef.current);
      dragValueRef.current = null;
      setDragPreviewSec(null);
    }
  }, [seek]);

  useEffect(() => {
    if (dragPreviewSec === null) return;
    window.addEventListener('pointerup', commitDrag, { once: true });
    window.addEventListener('pointercancel', commitDrag, { once: true });
    return () => {
      window.removeEventListener('pointerup', commitDrag);
      window.removeEventListener('pointercancel', commitDrag);
    };
  }, [commitDrag, dragPreviewSec]);

  const metrics = computeProgressMetrics(
    {
      currentTime,
      duration,
      chapters,
      currentChapterIndex,
      currentChapterStart,
      currentChapterEnd,
    },
    progressMode,
    dragPreviewSec
  );

  return (
    <div className="w-full max-w-xl flex items-center gap-2.5 text-[11px] tabular-nums">
      <span className="text-muted w-12 text-right">{formatTimestamp(metrics.elapsedSec)}</span>

      <SliderBar
        ariaLabel="Seek audiobook position"
        disabled={!hasBook || metrics.maxGlobalSec <= metrics.minGlobalSec}
        min={metrics.minGlobalSec}
        max={Math.max(metrics.minGlobalSec + 1, metrics.maxGlobalSec)}
        step={1}
        value={dragPreviewSec ?? currentTime}
        onChange={(val) => {
          dragValueRef.current = val;
          setDragPreviewSec(val);
        }}
        onKeyUp={commitDrag}
        className="flex-1"
      />

      <span className="text-muted w-14">-{formatTimestamp(metrics.remainingSec)}</span>

      {chapters.length > 0 && (
        <button
          type="button"
          onClick={() => void toggleProgressMode()}
          className="px-1.5 py-0.5 rounded bg-elevated hover:bg-border-subtle border border-border-subtle text-[10px] font-semibold text-secondary transition-colors"
          title="Switch progress bar between current chapter and total book"
        >
          {metrics.scopeLabel}
        </button>
      )}
    </div>
  );
});

const PlayerSecondaryControls = memo(function PlayerSecondaryControls() {
  const speed = useAppStore((s) => s.playback.speed);
  const volume = useAppStore((s) => s.playback.volume);
  const muted = useAppStore((s) => s.playback.muted);
  const sleepTimerMode = useAppStore((s) => s.playback.sleepTimerMode);
  const sleepTimerRemainingSec = useAppStore((s) => s.playback.sleepTimerRemainingSec);
  const overlayVisible = useAppStore((s) => s.overlayVisible);

  const { setSpeed, stepSpeed, setVolume, toggleMute, setSleepTimer, toggleOverlay } =
    usePlayerActions();

  const [speedMenuOpen, setSpeedMenuOpen] = useState(false);
  const [sleepMenuOpen, setSleepMenuOpen] = useState(false);

  const speedRef = useRef<HTMLDivElement | null>(null);
  const sleepRef = useRef<HTMLDivElement | null>(null);

  const closeSpeedMenu = useCallback(() => setSpeedMenuOpen(false), []);
  const closeSleepMenu = useCallback(() => setSleepMenuOpen(false), []);

  useDismissablePopover(speedRef, speedMenuOpen, closeSpeedMenu);
  useDismissablePopover(sleepRef, sleepMenuOpen, closeSleepMenu);

  return (
    <div className="flex items-center justify-end gap-2">
      <div ref={speedRef} className="relative">
        <button
          type="button"
          onClick={() => {
            setSpeedMenuOpen((v) => !v);
            setSleepMenuOpen(false);
          }}
          className="px-2.5 py-1.5 rounded-lg bg-elevated hover:bg-border-subtle border border-border-subtle text-xs font-semibold text-primary tabular-nums transition-colors"
          title="Playback speed"
        >
          {formatSpeedLabel(speed)}
        </button>

        {speedMenuOpen && (
          <div className="absolute right-0 bottom-11 w-48 rounded-2xl bg-card border border-border-strong shadow-2xl p-3 space-y-2.5 z-50">
            <div className="flex items-center justify-between text-xs">
              <span className="font-semibold text-secondary">Speed</span>
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  onClick={() => stepSpeed(-0.05)}
                  className="px-2 py-0.5 rounded bg-elevated hover:bg-border-subtle text-primary font-bold"
                >
                  -
                </button>
                <span className="px-1.5 font-semibold text-accent tabular-nums">
                  {speed.toFixed(2)}×
                </span>
                <button
                  type="button"
                  onClick={() => stepSpeed(0.05)}
                  className="px-2 py-0.5 rounded bg-elevated hover:bg-border-subtle text-primary font-bold"
                >
                  +
                </button>
              </div>
            </div>

            <div className="grid grid-cols-4 gap-1">
              {SPEED_PRESETS.map((rate) => (
                <button
                  key={rate}
                  type="button"
                  onClick={() => {
                    setSpeed(rate);
                    setSpeedMenuOpen(false);
                  }}
                  className={`py-1 rounded-lg text-[11px] font-semibold tabular-nums transition-colors ${
                    Math.abs(speed - rate) < 0.01
                      ? 'bg-accent text-accent-fg'
                      : 'bg-elevated text-secondary hover:text-primary'
                  }`}
                >
                  {rate}×
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      <div ref={sleepRef} className="relative">
        <button
          type="button"
          onClick={() => {
            setSleepMenuOpen((v) => !v);
            setSpeedMenuOpen(false);
          }}
          className={`inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg border text-xs font-semibold tabular-nums transition-colors ${
            sleepTimerMode !== 'off'
              ? 'bg-accent-soft border-accent/40 text-accent'
              : 'bg-elevated hover:bg-border-subtle border-border-subtle text-secondary hover:text-primary'
          }`}
          title="Sleep timer"
        >
          <Moon className="w-3.5 h-3.5" />
          {sleepTimerRemainingSec !== null && sleepTimerMode !== 'off' && (
            <span>{formatTimestamp(sleepTimerRemainingSec)}</span>
          )}
        </button>

        {sleepMenuOpen && (
          <div className="absolute right-0 bottom-11 w-44 rounded-2xl bg-card border border-border-strong shadow-2xl p-2 space-y-1 z-50 text-xs">
            <div className="px-2.5 py-1 text-[11px] font-semibold uppercase tracking-wider text-muted">
              Sleep Timer
            </div>
            {SLEEP_OPTIONS.map((opt) => (
              <button
                key={opt.label}
                type="button"
                onClick={() => {
                  setSleepTimer(opt.spec);
                  setSleepMenuOpen(false);
                }}
                className="w-full text-left px-2.5 py-1.5 rounded-lg hover:bg-elevated text-secondary hover:text-primary font-medium transition-colors"
              >
                {opt.label}
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="hidden sm:flex items-center gap-2 w-28">
        <button
          type="button"
          onClick={toggleMute}
          className="p-1.5 rounded-lg text-secondary hover:text-primary hover:bg-elevated transition-colors shrink-0"
          title={muted ? 'Unmute' : 'Mute'}
        >
          {muted || volume === 0 ? (
            <VolumeX className="w-4 h-4 text-muted" />
          ) : (
            <Volume2 className="w-4 h-4" />
          )}
        </button>
        <SliderBar
          ariaLabel="Volume"
          min={0}
          max={1}
          step={0.02}
          value={muted ? 0 : volume}
          alwaysShowThumb
          onChange={setVolume}
          className="flex-1"
        />
      </div>

      <button
        type="button"
        onClick={() => void toggleOverlay()}
        className={`p-2 rounded-xl border transition-colors ${
          overlayVisible
            ? 'bg-accent text-accent-fg border-accent shadow-sm'
            : 'bg-elevated hover:bg-border-subtle border-border-subtle text-secondary hover:text-primary'
        }`}
        title={overlayVisible ? 'Hide Overlay HUD' : 'Pop out Ultra-Minimal Overlay HUD'}
        aria-label="Toggle Overlay HUD"
      >
        <PictureInPicture2 className="w-4 h-4" />
      </button>
    </div>
  );
});

export const PlayerBar = memo(function PlayerBar() {
  return (
    <footer className="h-[84px] shrink-0 bg-card border-t border-border-subtle px-5 grid grid-cols-[minmax(180px,1fr)_minmax(320px,1.7fr)_minmax(200px,1fr)] items-center gap-4 select-none relative z-20">
      <PlayerTrackInfo />

      <div className="flex flex-col items-center justify-center gap-1.5 min-w-0">
        <PlayerTransportButtons />
        <PlayerScrubBar />
      </div>

      <PlayerSecondaryControls />
    </footer>
  );
});
