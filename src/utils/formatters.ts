import type { PlaybackSnapshot, ProgressDisplayMode } from '../types/abs';

export function formatTimestamp(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) {
    return '0:00';
  }
  const total = Math.floor(seconds);
  const hrs = Math.floor(total / 3600);
  const mins = Math.floor((total % 3600) / 60);
  const secs = total % 60;

  const pad = (n: number) => (n < 10 ? `0${n}` : `${n}`);
  if (hrs > 0) {
    return `${hrs}:${pad(mins)}:${pad(secs)}`;
  }
  return `${mins}:${pad(secs)}`;
}

export function formatTimestampHhMmSs(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) {
    return '00:00:00';
  }
  const total = Math.floor(seconds);
  const hrs = Math.floor(total / 3600);
  const mins = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  const pad = (n: number) => (n < 10 ? `0${n}` : `${n}`);
  return `${pad(hrs)}:${pad(mins)}:${pad(secs)}`;
}

export function formatDurationHuman(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) {
    return '0m';
  }
  const totalMinutes = Math.round(seconds / 60);
  if (totalMinutes < 1) {
    return '<1m';
  }
  const hrs = Math.floor(totalMinutes / 60);
  const mins = totalMinutes % 60;
  if (hrs === 0) {
    return `${mins}m`;
  }
  if (mins === 0) {
    return `${hrs}h`;
  }
  return `${hrs}h ${mins}m`;
}

export function formatRemainingHuman(currentTime: number, duration: number, speed = 1.0): string {
  if (!Number.isFinite(duration) || duration <= 0) {
    return '0m left';
  }
  const rawLeft = Math.max(0, duration - Math.max(0, currentTime));
  const effectiveSpeed = speed > 0 ? speed : 1.0;
  const adjusted = rawLeft / effectiveSpeed;
  if (adjusted < 30) {
    return 'Done';
  }
  return `${formatDurationHuman(adjusted)} left`;
}

export interface ProgressMetrics {
  percent: number;
  elapsedSec: number;
  remainingSec: number;
  totalSec: number;
  minGlobalSec: number;
  maxGlobalSec: number;
  scopeLabel: string;
}

export function computeProgressMetrics(
  playback: Pick<
    PlaybackSnapshot,
    | 'currentTime'
    | 'duration'
    | 'chapters'
    | 'currentChapterStart'
    | 'currentChapterEnd'
    | 'currentChapterIndex'
  >,
  mode: ProgressDisplayMode,
  previewGlobalSec?: number | null
): ProgressMetrics {
  const globalPos =
    previewGlobalSec !== undefined && previewGlobalSec !== null
      ? previewGlobalSec
      : playback.currentTime;

  const hasValidChapter =
    mode === 'chapter' &&
    playback.chapters.length > 0 &&
    playback.currentChapterEnd > playback.currentChapterStart;

  if (hasValidChapter) {
    const start = playback.currentChapterStart;
    const end = playback.currentChapterEnd;
    const total = Math.max(1, end - start);
    const elapsed = Math.min(total, Math.max(0, globalPos - start));
    const remaining = Math.max(0, total - elapsed);
    const percent = Math.min(100, Math.max(0, (elapsed / total) * 100));
    return {
      percent,
      elapsedSec: elapsed,
      remainingSec: remaining,
      totalSec: total,
      minGlobalSec: start,
      maxGlobalSec: end,
      scopeLabel: 'Chapter',
    };
  }

  const total = Math.max(1, playback.duration);
  const elapsed = Math.min(total, Math.max(0, globalPos));
  const remaining = Math.max(0, total - elapsed);
  const percent = playback.duration > 0 ? Math.min(100, Math.max(0, (elapsed / total) * 100)) : 0;

  return {
    percent,
    elapsedSec: elapsed,
    remainingSec: remaining,
    totalSec: playback.duration,
    minGlobalSec: 0,
    maxGlobalSec: Math.max(0, playback.duration),
    scopeLabel: 'Book',
  };
}

const FALLBACK_GRADIENTS = [
  'linear-gradient(145deg, #1E293B 0%, #312E81 100%)',
  'linear-gradient(145deg, #0F172A 0%, #1E3A8A 100%)',
  'linear-gradient(145deg, #1E1B4B 0%, #4338CA 100%)',
  'linear-gradient(145deg, #111827 0%, #334155 100%)',
  'linear-gradient(145deg, #172554 0%, #3730A3 100%)',
];

export function fallbackCoverGradient(seed: string): string {
  let hash = 0;
  for (let i = 0; i < seed.length; i++) {
    hash = (hash * 31 + seed.charCodeAt(i)) | 0;
  }
  const idx = Math.abs(hash) % FALLBACK_GRADIENTS.length;
  return FALLBACK_GRADIENTS[idx];
}

export function formatBytesHuman(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return '0 MB';
  }
  const mb = bytes / (1024 * 1024);
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(2)} GB`;
  }
  return `${mb.toFixed(mb < 10 ? 1 : 0)} MB`;
}

export function stripHtml(html: string | null | undefined): string {
  if (!html) return '';
  return html
    .replace(/<br\s*\/?>/gi, '\n')
    .replace(/<\/p>/gi, '\n\n')
    .replace(/<[^>]+>/g, '')
    .replace(/&nbsp;/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/\n{3,}/g, '\n\n')
    .trim();
}
