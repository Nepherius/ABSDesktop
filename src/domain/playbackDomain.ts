import type { AbsBookmark } from '../types/abs';

export function upsertBookmarkSorted(
  existing: readonly AbsBookmark[],
  incoming: AbsBookmark
): AbsBookmark[] {
  const targetSec = Math.round(incoming.time);
  const filtered = existing.filter((b) => Math.round(b.time) !== targetSec);
  return [...filtered, incoming].sort((a, b) => a.time - b.time);
}

export function removeBookmarkAtTime(
  existing: readonly AbsBookmark[],
  time: number
): AbsBookmark[] {
  const targetSec = Math.round(time);
  return existing.filter((b) => Math.round(b.time) !== targetSec);
}

export function seekTargetFromPointerRatio(
  ratio: number,
  minGlobalSec: number,
  maxGlobalSec: number
): number {
  const clamped = Math.min(1, Math.max(0, ratio));
  if (maxGlobalSec <= minGlobalSec) {
    return minGlobalSec;
  }
  return minGlobalSec + clamped * (maxGlobalSec - minGlobalSec);
}

export function clampPlaybackSpeed(rate: number): number {
  const rounded = Math.round(rate * 100) / 100;
  return Math.min(3.0, Math.max(0.5, rounded));
}

export function formatSpeedLabel(speed: number): string {
  return `${speed
    .toFixed(2)
    .replace(/\.00$/, '.0')
    .replace(/(\.\d)0$/, '$1')}×`;
}

export function resolveBookLiveProgress(params: {
  bookProgress: number;
  bookCurrentTime: number;
  bookDuration: number;
  isCurrentBook: boolean;
  liveCurrentTime: number;
  liveDuration: number;
}): { progress: number; currentTime: number } {
  if (!params.isCurrentBook) {
    return {
      progress: params.bookProgress,
      currentTime: params.bookCurrentTime,
    };
  }
  const denom = params.liveDuration > 0 ? params.liveDuration : params.bookDuration;
  const progress =
    denom > 0 ? Math.min(1, Math.max(0, params.liveCurrentTime / denom)) : params.bookProgress;
  return {
    progress,
    currentTime: params.liveCurrentTime,
  };
}
