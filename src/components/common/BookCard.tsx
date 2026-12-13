import { CheckCircle2, HardDriveDownload, Pause, Play } from 'lucide-react';
import { memo, useCallback } from 'react';
import { buildCoverUrl } from '../../domain/mediaUrls';
import { resolveBookLiveProgress } from '../../domain/playbackDomain';
import { usePlayerActions } from '../../hooks/controllers/usePlayerActions';
import { useAppStore } from '../../store/useAppStore';
import type { BookSummary } from '../../types/abs';
import { formatDurationHuman, formatRemainingHuman } from '../../utils/formatters';
import { CoverImage } from './CoverImage';

interface BookCardProps {
  book: BookSummary;
  showSequence?: boolean;
}

/// Memoized audiobook card using narrow primitive selectors so 4 Hz playback ticks
/// ONLY re-render the 1 currently playing card rather than all 100+ cards in the grid.
export const BookCard = memo(function BookCard({ book, showSequence = false }: BookCardProps) {
  const openBookDetail = useAppStore((s) => s.openBookDetail);
  const coverBaseUrl = useAppStore((s) => s.coverBaseUrl);

  const isCurrentBook = useAppStore((s) => s.playback.libraryItemId === book.id);
  const isDownloaded = useAppStore((s) => s.downloadedIds.includes(book.id));
  const isActivelyPlaying = useAppStore(
    (s) => s.playback.libraryItemId === book.id && s.playback.status === 'playing'
  );
  const liveCurrentTime = useAppStore((s) =>
    s.playback.libraryItemId === book.id ? s.playback.currentTime : book.currentTime
  );
  const liveDuration = useAppStore((s) =>
    s.playback.libraryItemId === book.id ? s.playback.duration : book.duration
  );
  const playbackSpeed = useAppStore((s) => s.playback.speed);

  const { playOrToggleItem } = usePlayerActions();

  const { progress: effectiveProgress, currentTime: effectiveCurrentTime } =
    resolveBookLiveProgress({
      bookProgress: book.progress,
      bookCurrentTime: book.currentTime,
      bookDuration: book.duration,
      isCurrentBook,
      liveCurrentTime,
      liveDuration,
    });

  const handlePlayClick = useCallback(
    (e: React.MouseEvent) => {
      e.stopPropagation();
      playOrToggleItem(book.id);
    },
    [book.id, playOrToggleItem]
  );

  const coverSrc = buildCoverUrl(coverBaseUrl, book.id, book.hasCover, 400);

  return (
    <div
      onClick={() => openBookDetail(book.id)}
      role="button"
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          openBookDetail(book.id);
        }
      }}
      className="group flex flex-col rounded-xl bg-card border border-border-subtle hover:border-border-strong p-2.5 transition-all duration-150 cursor-pointer text-left shadow-sm hover:shadow-md"
    >
      <div className="relative aspect-square w-full rounded-lg overflow-hidden bg-elevated">
        <CoverImage
          src={coverSrc}
          title={book.title}
          className="w-full h-full transition-transform duration-200 group-hover:scale-[1.02]"
        />

        {showSequence && book.seriesSequence && (
          <span className="absolute top-2 left-2 px-2 py-0.5 rounded-md text-[11px] font-semibold bg-black/75 text-white backdrop-blur-sm tabular-nums">
            #{book.seriesSequence}
          </span>
        )}

        {book.isFinished && !isCurrentBook ? (
          <span
            className="absolute top-2 right-2 p-1 rounded-full bg-emerald-500/90 text-white shadow"
            title="Finished"
          >
            <CheckCircle2 className="w-3.5 h-3.5" />
          </span>
        ) : isDownloaded ? (
          <span
            className="absolute top-2 right-2 p-1 rounded-full bg-accent/90 text-white shadow"
            title="Available Offline"
          >
            <HardDriveDownload className="w-3.5 h-3.5" />
          </span>
        ) : null}

        <button
          type="button"
          onClick={handlePlayClick}
          aria-label={isActivelyPlaying ? `Pause ${book.title}` : `Play ${book.title}`}
          className={`absolute bottom-2.5 right-2.5 w-10 h-10 rounded-full flex items-center justify-center bg-accent hover:bg-accent-hover text-accent-fg shadow-lg transition-all duration-150 ${
            isCurrentBook
              ? 'opacity-100 translate-y-0'
              : 'opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 focus:opacity-100'
          }`}
        >
          {isActivelyPlaying ? (
            <Pause className="w-4 h-4 fill-current" />
          ) : (
            <Play className="w-4 h-4 fill-current ml-0.5" />
          )}
        </button>

        {effectiveProgress > 0 && (
          <div className="absolute bottom-0 inset-x-0 h-1 bg-black/50">
            <div
              className="h-full bg-accent transition-all duration-200"
              style={{ width: `${Math.min(100, Math.round(effectiveProgress * 100))}%` }}
            />
          </div>
        )}
      </div>

      <div className="mt-2.5 min-w-0 flex-1 flex flex-col justify-between">
        <div>
          <h3
            className={`text-sm font-semibold truncate ${
              isCurrentBook ? 'text-accent' : 'text-primary'
            }`}
            title={book.title}
          >
            {book.title}
          </h3>
          <p className="text-xs text-muted truncate mt-0.5" title={book.authorName}>
            {book.authorName}
          </p>
        </div>

        <div className="mt-2 flex items-center justify-between text-[11px] text-muted tabular-nums">
          {book.isFinished && !isCurrentBook ? (
            <span className="text-emerald-500 font-medium">Finished</span>
          ) : effectiveCurrentTime > 5 ? (
            <span>{formatRemainingHuman(effectiveCurrentTime, book.duration, playbackSpeed)}</span>
          ) : (
            <span>{formatDurationHuman(book.duration)}</span>
          )}

          {effectiveProgress > 0 && !book.isFinished && (
            <span className="font-medium text-secondary">
              {Math.round(effectiveProgress * 100)}%
            </span>
          )}
        </div>
      </div>
    </div>
  );
});
