import {
  ArrowLeft,
  Bookmark,
  Check,
  CheckCircle2,
  Download,
  Edit3,
  HardDriveDownload,
  ListMusic,
  Loader2,
  Pause,
  Play,
  Plus,
  RotateCcw,
  Trash2,
  X,
} from 'lucide-react';
import { memo, useState } from 'react';
import { buildCoverUrl } from '../../domain/mediaUrls';
import { useBookDetailController } from '../../hooks/controllers/useBookDetailController';
import { useAppStore } from '../../store/useAppStore';
import type { AbsBookmark, Chapter } from '../../types/abs';
import {
  formatBytesHuman,
  formatDurationHuman,
  formatRemainingHuman,
  formatTimestamp,
  stripHtml,
} from '../../utils/formatters';
import { CoverImage } from '../common/CoverImage';

interface ChapterListPanelProps {
  chapters: readonly Chapter[];
  activeChapterIndex: number | null;
  onSelectChapter: (startSec: number) => void;
}

/// Memoized chapter list: only re-renders when chapters or activeChapterIndex changes,
/// completely insulated from 4 Hz playback position ticks.
const ChapterListPanel = memo(function ChapterListPanel({
  chapters,
  activeChapterIndex,
  onSelectChapter,
}: ChapterListPanelProps) {
  if (chapters.length === 0) {
    return (
      <div className="p-8 text-center text-xs text-muted">
        No embedded chapters available for this audiobook.
      </div>
    );
  }

  return (
    <div className="divide-y divide-border-subtle max-h-[460px] overflow-y-auto">
      {chapters.map((ch, idx) => {
        const isActiveChapter = activeChapterIndex === idx;
        const chDuration = Math.max(0, ch.end - ch.start);
        return (
          <button
            key={`${ch.id}-${idx}`}
            type="button"
            onClick={() => onSelectChapter(ch.start)}
            className={`w-full px-5 py-3 flex items-center justify-between gap-4 text-left transition-colors ${
              isActiveChapter ? 'bg-accent-soft text-accent' : 'hover:bg-elevated text-primary'
            }`}
          >
            <div className="flex items-center gap-3.5 min-w-0">
              <span className="w-7 text-xs text-muted tabular-nums shrink-0">{idx + 1}</span>
              <span className="text-xs font-medium truncate">{ch.title}</span>
            </div>

            <div className="flex items-center gap-4 shrink-0 text-xs tabular-nums">
              <span className="text-muted">{formatDurationHuman(chDuration)}</span>
              <span className="font-medium text-secondary w-16 text-right">
                {formatTimestamp(ch.start)}
              </span>
            </div>
          </button>
        );
      })}
    </div>
  );
});

interface BookmarkListPanelProps {
  bookmarks: readonly AbsBookmark[];
  newBookmarkOpen: boolean;
  liveTime: number;
  onCloseNewForm: () => void;
  onCreateBookmark: (title: string) => Promise<void>;
  onJumpToBookmark: (time: number) => void;
  onRenameBookmark: (time: number, title: string) => Promise<void>;
  onDeleteBookmark: (time: number) => Promise<void>;
}

function BookmarkListPanel({
  bookmarks,
  newBookmarkOpen,
  liveTime,
  onCloseNewForm,
  onCreateBookmark,
  onJumpToBookmark,
  onRenameBookmark,
  onDeleteBookmark,
}: BookmarkListPanelProps) {
  const [newBookmarkTitle, setNewBookmarkTitle] = useState('');
  const [editingTime, setEditingTime] = useState<number | null>(null);
  const [editingTitle, setEditingTitle] = useState('');

  const handleSubmitCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    await onCreateBookmark(newBookmarkTitle);
    setNewBookmarkTitle('');
    onCloseNewForm();
  };

  const handleCommitRename = async (time: number) => {
    await onRenameBookmark(time, editingTitle);
    setEditingTime(null);
    setEditingTitle('');
  };

  return (
    <div className="divide-y divide-border-subtle">
      {newBookmarkOpen && (
        <form
          onSubmit={(e) => void handleSubmitCreate(e)}
          className="p-4 bg-elevated/60 flex items-center gap-2.5"
        >
          <span className="px-2.5 py-1.5 rounded-lg bg-card border border-border-subtle text-xs font-semibold text-accent tabular-nums">
            {formatTimestamp(liveTime)}
          </span>
          <input
            type="text"
            autoFocus
            value={newBookmarkTitle}
            onChange={(e) => setNewBookmarkTitle(e.target.value)}
            placeholder="Bookmark note or label…"
            className="flex-1 px-3 py-1.5 rounded-lg bg-card border border-border-subtle focus:border-accent text-xs text-primary outline-none"
          />
          <button
            type="submit"
            className="px-3 py-1.5 rounded-lg bg-accent hover:bg-accent-hover text-accent-fg text-xs font-semibold"
          >
            Save
          </button>
          <button
            type="button"
            onClick={onCloseNewForm}
            className="p-1.5 rounded-lg text-muted hover:text-primary"
          >
            <X className="w-4 h-4" />
          </button>
        </form>
      )}

      {bookmarks.length === 0 ? (
        <div className="p-8 text-center text-xs text-muted">
          No bookmarks saved for this audiobook yet.
        </div>
      ) : (
        bookmarks.map((bm) => {
          const isEditing = editingTime !== null && Math.round(editingTime) === Math.round(bm.time);
          return (
            <div
              key={Math.round(bm.time)}
              className="px-5 py-3 flex items-center justify-between gap-3 hover:bg-elevated/60 transition-colors"
            >
              {isEditing ? (
                <div className="flex-1 flex items-center gap-2">
                  <span className="text-xs font-semibold text-accent tabular-nums w-16">
                    {formatTimestamp(bm.time)}
                  </span>
                  <input
                    type="text"
                    autoFocus
                    value={editingTitle}
                    onChange={(e) => setEditingTitle(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') void handleCommitRename(bm.time);
                      if (e.key === 'Escape') setEditingTime(null);
                    }}
                    className="flex-1 px-2.5 py-1 rounded-lg bg-card border border-accent text-xs text-primary outline-none"
                  />
                  <button
                    type="button"
                    onClick={() => void handleCommitRename(bm.time)}
                    className="p-1.5 rounded-lg text-emerald-400 hover:bg-card"
                    title="Save"
                  >
                    <Check className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setEditingTime(null)}
                    className="p-1.5 rounded-lg text-muted hover:bg-card"
                    title="Cancel"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              ) : (
                <>
                  <button
                    type="button"
                    onClick={() => onJumpToBookmark(bm.time)}
                    className="flex-1 flex items-center gap-3.5 min-w-0 text-left"
                  >
                    <span className="px-2 py-0.5 rounded-md bg-accent-soft text-accent text-xs font-semibold tabular-nums shrink-0">
                      {formatTimestamp(bm.time)}
                    </span>
                    <span className="text-xs font-medium text-primary truncate">{bm.title}</span>
                  </button>

                  <div className="flex items-center gap-1 shrink-0">
                    <button
                      type="button"
                      onClick={() => {
                        setEditingTime(bm.time);
                        setEditingTitle(bm.title);
                      }}
                      className="p-1.5 rounded-lg text-muted hover:text-primary hover:bg-card transition-colors"
                      title="Rename bookmark"
                    >
                      <Edit3 className="w-3.5 h-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => void onDeleteBookmark(bm.time)}
                      className="p-1.5 rounded-lg text-muted hover:text-red-400 hover:bg-card transition-colors"
                      title="Delete bookmark"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </>
              )}
            </div>
          );
        })
      )}
    </div>
  );
}

export function BookDetailView({ itemId }: { itemId: string }) {
  const clearSubView = useAppStore((s) => s.clearSubView);
  const openAuthorDetail = useAppStore((s) => s.openAuthorDetail);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const coverBaseUrl = useAppStore((s) => s.coverBaseUrl);

  const {
    detail,
    loading,
    error,
    isCurrentBook,
    isPlaying,
    isDownloaded,
    downloadProgress,
    downloadActionError,
    activeChapterIndex,
    liveTime,
    liveProgress,
    playbackSpeed,
    handlePrimaryPlay,
    handlePlayFromTimestamp,
    handleToggleFinished,
    handleStartDownload,
    handleRemoveDownload,
    createBookmarkAtCurrentTime,
    renameBookmark,
    deleteBookmark,
  } = useBookDetailController(itemId);

  const [activeSubTab, setActiveSubTab] = useState<'chapters' | 'bookmarks'>('chapters');
  const [synopsisExpanded, setSynopsisExpanded] = useState(false);
  const [newBookmarkOpen, setNewBookmarkOpen] = useState(false);

  if (loading) {
    return (
      <div className="p-8 py-24 flex items-center justify-center gap-2 text-muted text-sm">
        <Loader2 className="w-4 h-4 animate-spin text-accent" />
        <span>Loading audiobook details…</span>
      </div>
    );
  }

  if (error || !detail) {
    return (
      <div className="p-8 space-y-4">
        <button
          type="button"
          onClick={clearSubView}
          className="inline-flex items-center gap-1.5 text-xs font-semibold text-muted hover:text-primary"
        >
          <ArrowLeft className="w-3.5 h-3.5" />
          <span>Back</span>
        </button>
        <div className="rounded-2xl bg-card border border-border-subtle p-8 text-xs text-red-400">
          {error ?? 'Audiobook not found'}
        </div>
      </div>
    );
  }

  const { summary, chapters, bookmarks } = detail;
  const synopsis = stripHtml(detail.description);
  const coverSrc = buildCoverUrl(coverBaseUrl, summary.id, summary.hasCover, 600);

  return (
    <div className="p-6 md:p-8 max-w-[1200px] mx-auto space-y-6">
      <button
        type="button"
        onClick={clearSubView}
        className="inline-flex items-center gap-1.5 text-xs font-semibold text-muted hover:text-primary transition-colors"
      >
        <ArrowLeft className="w-3.5 h-3.5" />
        <span>Back</span>
      </button>

      <div className="rounded-2xl bg-card border border-border-subtle p-6 flex flex-col md:flex-row gap-6 shadow-sm">
        <div className="w-44 h-44 md:w-52 md:h-52 rounded-xl overflow-hidden shrink-0 bg-elevated shadow-md mx-auto md:mx-0">
          <CoverImage src={coverSrc} title={summary.title} className="w-full h-full" />
        </div>

        <div className="min-w-0 flex-1 flex flex-col justify-between space-y-4">
          <div className="space-y-2">
            {summary.seriesName && (
              <button
                type="button"
                onClick={() => setActiveTab('series')}
                className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-accent-soft text-accent text-xs font-semibold hover:opacity-90 transition-opacity"
              >
                <span>{summary.seriesName}</span>
                {summary.seriesSequence && <span>· #{summary.seriesSequence}</span>}
              </button>
            )}

            <h1 className="text-2xl font-bold tracking-tight text-primary">{summary.title}</h1>
            {summary.subtitle && (
              <p className="text-sm text-secondary font-medium">{summary.subtitle}</p>
            )}

            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted pt-0.5">
              <span>
                By{' '}
                {summary.authorId ? (
                  <button
                    type="button"
                    onClick={() => openAuthorDetail(summary.authorId!)}
                    className="text-primary hover:text-accent font-semibold transition-colors"
                  >
                    {summary.authorName}
                  </button>
                ) : (
                  <span className="text-primary font-semibold">{summary.authorName}</span>
                )}
              </span>

              {summary.narratorName && (
                <>
                  <span>·</span>
                  <span>
                    Narrated by <span className="text-secondary">{summary.narratorName}</span>
                  </span>
                </>
              )}

              {detail.publishedYear && (
                <>
                  <span>·</span>
                  <span className="tabular-nums">{detail.publishedYear}</span>
                </>
              )}

              <span>·</span>
              <span className="tabular-nums">{formatDurationHuman(summary.duration)}</span>
            </div>

            {summary.genres.length > 0 && (
              <div className="flex flex-wrap gap-1.5 pt-1">
                {summary.genres.slice(0, 5).map((g) => (
                  <span
                    key={g}
                    className="px-2 py-0.5 rounded-md bg-elevated border border-border-subtle text-[11px] text-secondary"
                  >
                    {g}
                  </span>
                ))}
              </div>
            )}
          </div>

          <div className="space-y-3 pt-2">
            {(liveProgress > 0 || summary.isFinished) && (
              <div className="space-y-1.5 max-w-md">
                <div className="flex items-center justify-between text-xs tabular-nums">
                  <span className="text-secondary font-medium">
                    {summary.isFinished && !isCurrentBook
                      ? 'Finished'
                      : `${Math.round(liveProgress * 100)}% · ${formatTimestamp(liveTime)}`}
                  </span>
                  <span className="text-muted">
                    {formatRemainingHuman(liveTime, summary.duration, playbackSpeed)}
                  </span>
                </div>
                <div className="h-1.5 w-full rounded-full progress-track overflow-hidden">
                  <div
                    className="h-full bg-accent rounded-full transition-all"
                    style={{ width: `${Math.min(100, Math.round(liveProgress * 100))}%` }}
                  />
                </div>
              </div>
            )}

            <div className="flex flex-wrap items-center gap-2.5">
              <button
                type="button"
                onClick={handlePrimaryPlay}
                className="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-accent hover:bg-accent-hover text-accent-fg font-semibold text-sm shadow-sm transition-colors"
              >
                {isPlaying ? (
                  <>
                    <Pause className="w-4 h-4 fill-current" />
                    <span>Pause</span>
                  </>
                ) : (
                  <>
                    <Play className="w-4 h-4 fill-current" />
                    <span>{liveTime > 5 && !summary.isFinished ? 'Resume' : 'Play'}</span>
                  </>
                )}
              </button>

              <button
                type="button"
                onClick={() => void handleToggleFinished()}
                className="inline-flex items-center gap-1.5 px-3.5 py-2.5 rounded-xl bg-elevated hover:bg-border-subtle border border-border-subtle text-xs font-semibold text-secondary hover:text-primary transition-colors"
              >
                {summary.isFinished ? (
                  <>
                    <RotateCcw className="w-3.5 h-3.5" />
                    <span>Reset Progress</span>
                  </>
                ) : (
                  <>
                    <CheckCircle2 className="w-3.5 h-3.5" />
                    <span>Mark Finished</span>
                  </>
                )}
              </button>

              {downloadProgress?.status === 'downloading' ? (
                <div className="inline-flex items-center gap-2 px-3.5 py-2.5 rounded-xl bg-accent-soft border border-accent/30 text-xs font-semibold text-accent tabular-nums">
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  <span>
                    Downloading{' '}
                    {downloadProgress.totalTracks > 0
                      ? `${downloadProgress.completedTracks}/${downloadProgress.totalTracks} · `
                      : ''}
                    {formatBytesHuman(downloadProgress.downloadedBytes)}
                  </span>
                </div>
              ) : isDownloaded ? (
                <button
                  type="button"
                  onClick={() => void handleRemoveDownload()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2.5 rounded-xl bg-accent-soft hover:bg-red-500/15 border border-accent/30 hover:border-red-500/40 text-xs font-semibold text-accent hover:text-red-400 transition-colors"
                  title="Click to remove offline download"
                >
                  <HardDriveDownload className="w-3.5 h-3.5" />
                  <span>Downloaded · Remove</span>
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => void handleStartDownload()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2.5 rounded-xl bg-elevated hover:bg-border-subtle border border-border-subtle text-xs font-semibold text-secondary hover:text-primary transition-colors"
                >
                  <Download className="w-3.5 h-3.5" />
                  <span>Download Offline</span>
                </button>
              )}
            </div>

            {(downloadActionError || downloadProgress?.error) && (
              <div className="text-xs text-red-400">
                {downloadActionError ?? downloadProgress?.error}
              </div>
            )}
          </div>
        </div>
      </div>

      {synopsis && (
        <div className="rounded-2xl bg-card border border-border-subtle p-5 space-y-2">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-muted">Synopsis</h2>
          <p
            className={`text-xs text-secondary leading-relaxed whitespace-pre-line ${
              synopsisExpanded ? '' : 'line-clamp-4'
            }`}
          >
            {synopsis}
          </p>
          {synopsis.length > 320 && (
            <button
              type="button"
              onClick={() => setSynopsisExpanded((v) => !v)}
              className="text-xs font-semibold text-accent hover:text-accent-hover"
            >
              {synopsisExpanded ? 'Show less' : 'Read more'}
            </button>
          )}
        </div>
      )}

      <div className="rounded-2xl bg-card border border-border-subtle overflow-hidden">
        <div className="px-5 py-3.5 border-b border-border-subtle flex flex-wrap items-center justify-between gap-3">
          <div className="inline-flex items-center gap-1 p-1 rounded-xl bg-elevated border border-border-subtle">
            <button
              type="button"
              onClick={() => setActiveSubTab('chapters')}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                activeSubTab === 'chapters'
                  ? 'bg-card text-primary shadow-sm'
                  : 'text-muted hover:text-primary'
              }`}
            >
              <ListMusic className="w-3.5 h-3.5" />
              <span>Chapters ({chapters.length})</span>
            </button>

            <button
              type="button"
              onClick={() => setActiveSubTab('bookmarks')}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                activeSubTab === 'bookmarks'
                  ? 'bg-card text-primary shadow-sm'
                  : 'text-muted hover:text-primary'
              }`}
            >
              <Bookmark className="w-3.5 h-3.5" />
              <span>Bookmarks ({bookmarks.length})</span>
            </button>
          </div>

          {activeSubTab === 'bookmarks' && (
            <button
              type="button"
              onClick={() => setNewBookmarkOpen((v) => !v)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-accent-soft text-accent hover:opacity-90 text-xs font-semibold transition-opacity"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>Bookmark at {formatTimestamp(liveTime)}</span>
            </button>
          )}
        </div>

        {activeSubTab === 'chapters' ? (
          <ChapterListPanel
            chapters={chapters}
            activeChapterIndex={activeChapterIndex}
            onSelectChapter={handlePlayFromTimestamp}
          />
        ) : (
          <BookmarkListPanel
            bookmarks={bookmarks}
            newBookmarkOpen={newBookmarkOpen}
            liveTime={liveTime}
            onCloseNewForm={() => setNewBookmarkOpen(false)}
            onCreateBookmark={createBookmarkAtCurrentTime}
            onJumpToBookmark={handlePlayFromTimestamp}
            onRenameBookmark={renameBookmark}
            onDeleteBookmark={deleteBookmark}
          />
        )}
      </div>
    </div>
  );
}
