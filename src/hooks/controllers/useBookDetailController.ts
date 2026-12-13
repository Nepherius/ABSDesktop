import { useCallback, useEffect, useState } from 'react';
import {
  removeBookmarkAtTime,
  resolveBookLiveProgress,
  upsertBookmarkSorted,
} from '../../domain/playbackDomain';
import { getBackendGateway } from '../../services/backendGateway';
import { useAppStore } from '../../store/useAppStore';
import type { BookDetail } from '../../types/abs';
import { formatTimestamp } from '../../utils/formatters';

export function useBookDetailController(itemId: string) {
  const refreshHome = useAppStore((s) => s.refreshHome);
  const isDownloaded = useAppStore((s) => s.downloadedIds.includes(itemId));
  const downloadProgress = useAppStore((s) => s.activeDownloads[itemId] ?? null);
  const startBookDownload = useAppStore((s) => s.startBookDownload);
  const removeBookDownload = useAppStore((s) => s.removeBookDownload);

  // Fine-grained selectors: only subscribe to live ticks when `itemId` IS the active book!
  const isCurrentBook = useAppStore((s) => s.playback.libraryItemId === itemId);
  const isPlaying = useAppStore(
    (s) => s.playback.libraryItemId === itemId && s.playback.status === 'playing'
  );
  const activeChapterIndex = useAppStore((s) =>
    s.playback.libraryItemId === itemId ? s.playback.currentChapterIndex : null
  );
  const activePlaybackTime = useAppStore((s) =>
    s.playback.libraryItemId === itemId ? s.playback.currentTime : 0
  );
  const activePlaybackDuration = useAppStore((s) =>
    s.playback.libraryItemId === itemId ? s.playback.duration : 0
  );
  const playbackSpeed = useAppStore((s) => s.playback.speed);

  const [detail, setDetail] = useState<BookDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [downloadActionError, setDownloadActionError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);

    getBackendGateway()
      .getItemDetail(itemId)
      .then((res) => {
        if (!cancelled) {
          setDetail(res);
          setLoading(false);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [itemId]);

  const summary = detail?.summary ?? null;
  const { progress: liveProgress, currentTime: liveTime } = resolveBookLiveProgress({
    bookProgress: summary?.progress ?? 0,
    bookCurrentTime: summary?.currentTime ?? 0,
    bookDuration: summary?.duration ?? 0,
    isCurrentBook,
    liveCurrentTime: activePlaybackTime,
    liveDuration: activePlaybackDuration,
  });

  const handlePrimaryPlay = useCallback(() => {
    if (!summary) return;
    const gateway = getBackendGateway();
    if (isCurrentBook) {
      void gateway.togglePlayPause();
    } else {
      void gateway.playItem(summary.id);
    }
  }, [isCurrentBook, summary]);

  const handlePlayFromTimestamp = useCallback(
    (seconds: number) => {
      if (!summary) return;
      const gateway = getBackendGateway();
      if (isCurrentBook) {
        void gateway.seek(seconds);
        if (!isPlaying) {
          void gateway.play();
        }
      } else {
        void gateway.playItem(summary.id, seconds);
      }
    },
    [isCurrentBook, isPlaying, summary]
  );

  const handleToggleFinished = useCallback(async () => {
    if (!summary) return;
    const gateway = getBackendGateway();
    const nextFinished = !summary.isFinished;
    await gateway.setItemFinished(
      summary.id,
      nextFinished,
      nextFinished ? summary.duration : 0,
      summary.duration
    );
    const refreshed = await gateway.getItemDetail(summary.id);
    setDetail(refreshed);
    void refreshHome();
  }, [refreshHome, summary]);

  const createBookmarkAtCurrentTime = useCallback(
    async (rawTitle: string) => {
      if (!detail) return;
      const targetSec = Math.max(0, Math.round(liveTime));
      const title = rawTitle.trim() || `Bookmark at ${formatTimestamp(targetSec)}`;
      const created = await getBackendGateway().createBookmark(detail.summary.id, targetSec, title);
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              bookmarks: upsertBookmarkSorted(prev.bookmarks, created),
            }
          : prev
      );
    },
    [detail, liveTime]
  );

  const renameBookmark = useCallback(
    async (time: number, rawTitle: string) => {
      if (!detail) return;
      const title = rawTitle.trim();
      if (!title) return;
      const updated = await getBackendGateway().updateBookmark(detail.summary.id, time, title);
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              bookmarks: upsertBookmarkSorted(prev.bookmarks, updated),
            }
          : prev
      );
    },
    [detail]
  );

  const deleteBookmark = useCallback(
    async (time: number) => {
      if (!detail) return;
      await getBackendGateway().deleteBookmark(detail.summary.id, time);
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              bookmarks: removeBookmarkAtTime(prev.bookmarks, time),
            }
          : prev
      );
    },
    [detail]
  );

  const handleStartDownload = useCallback(async () => {
    setDownloadActionError(null);
    try {
      await startBookDownload(itemId);
    } catch (err) {
      setDownloadActionError(err instanceof Error ? err.message : String(err));
    }
  }, [itemId, startBookDownload]);

  const handleRemoveDownload = useCallback(async () => {
    setDownloadActionError(null);
    try {
      await removeBookDownload(itemId);
    } catch (err) {
      setDownloadActionError(err instanceof Error ? err.message : String(err));
    }
  }, [itemId, removeBookDownload]);

  return {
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
  };
}
