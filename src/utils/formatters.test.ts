import { describe, expect, it } from 'vitest';
import {
  computeProgressMetrics,
  formatBytesHuman,
  formatDurationHuman,
  formatRemainingHuman,
  formatTimestamp,
  formatTimestampHhMmSs,
  stripHtml,
} from './formatters';

describe('formatters', () => {
  it('formats timestamps with tabular minutes and hours', () => {
    expect(formatTimestamp(0)).toBe('0:00');
    expect(formatTimestamp(-15)).toBe('0:00');
    expect(formatTimestamp(65)).toBe('1:05');
    expect(formatTimestamp(3862)).toBe('1:04:22');
  });

  it('formats strict hh:mm:ss timestamps with zero-padded hours', () => {
    expect(formatTimestampHhMmSs(0)).toBe('00:00:00');
    expect(formatTimestampHhMmSs(-5)).toBe('00:00:00');
    expect(formatTimestampHhMmSs(65)).toBe('00:01:05');
    expect(formatTimestampHhMmSs(3862)).toBe('01:04:22');
    expect(formatTimestampHhMmSs(45489)).toBe('12:38:09');
  });

  it('formats human durations concisely', () => {
    expect(formatDurationHuman(0)).toBe('0m');
    expect(formatDurationHuman(20)).toBe('<1m');
    expect(formatDurationHuman(2700)).toBe('45m');
    expect(formatDurationHuman(7200)).toBe('2h');
    expect(formatDurationHuman(9000)).toBe('2h 30m');
  });

  it('computes remaining listening time adjusted for playback speed', () => {
    expect(formatRemainingHuman(1800, 5400, 1.0)).toBe('1h left');
    expect(formatRemainingHuman(1800, 5400, 2.0)).toBe('30m left');
    expect(formatRemainingHuman(5390, 5400, 1.0)).toBe('Done');
  });

  it('computes chapter vs book progress metrics accurately', () => {
    const sample = {
      currentTime: 900,
      duration: 3600,
      chapters: [
        { id: 0, start: 0, end: 600, title: 'Ch 1' },
        { id: 1, start: 600, end: 1800, title: 'Ch 2' },
      ],
      currentChapterIndex: 1,
      currentChapterStart: 600,
      currentChapterEnd: 1800,
    };

    const chapterMetrics = computeProgressMetrics(sample, 'chapter');
    expect(chapterMetrics.scopeLabel).toBe('Chapter');
    expect(chapterMetrics.elapsedSec).toBe(300);
    expect(chapterMetrics.remainingSec).toBe(900);
    expect(chapterMetrics.percent).toBeCloseTo(25, 4);

    const bookMetrics = computeProgressMetrics(sample, 'book');
    expect(bookMetrics.scopeLabel).toBe('Book');
    expect(bookMetrics.elapsedSec).toBe(900);
    expect(bookMetrics.remainingSec).toBe(2700);
    expect(bookMetrics.percent).toBeCloseTo(25, 4);

    const previewMetrics = computeProgressMetrics(sample, 'chapter', 1200);
    expect(previewMetrics.percent).toBeCloseTo(50, 4);
  });

  it('strips HTML tags and decodes common entities cleanly', () => {
    expect(stripHtml('<p>Hello &amp; welcome<br/>to <b>Arrakis</b>.</p>')).toBe(
      'Hello & welcome\nto Arrakis.'
    );
  });

  it('formats byte sizes into human MB and GB labels', () => {
    expect(formatBytesHuman(0)).toBe('0 MB');
    expect(formatBytesHuman(5 * 1024 * 1024)).toBe('5.0 MB');
    expect(formatBytesHuman(180 * 1024 * 1024)).toBe('180 MB');
    expect(formatBytesHuman(1.5 * 1024 * 1024 * 1024)).toBe('1.50 GB');
  });
});
