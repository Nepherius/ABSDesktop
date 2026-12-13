import { describe, expect, it } from 'vitest';
import {
  describeCredentialStore,
  extractServerHostLabel,
  isInsecureRemoteServer,
  normalizeServerInput,
} from './authDomain';
import { buildAuthorImageUrl, buildCoverUrl } from './mediaUrls';
import {
  clampPlaybackSpeed,
  formatSpeedLabel,
  removeBookmarkAtTime,
  resolveBookLiveProgress,
  seekTargetFromPointerRatio,
  upsertBookmarkSorted,
} from './playbackDomain';

describe('domain services', () => {
  it('flags plain http only for non-local servers', () => {
    expect(isInsecureRemoteServer('http://abs.example.com')).toBe(true);
    expect(isInsecureRemoteServer('http://8.8.8.8:13378')).toBe(true);
    expect(isInsecureRemoteServer('https://abs.example.com')).toBe(false);
    expect(isInsecureRemoteServer('abs.example.com')).toBe(false);
    expect(isInsecureRemoteServer('http://192.168.1.50:13378')).toBe(false);
    expect(isInsecureRemoteServer('http://172.20.0.5')).toBe(false);
    expect(isInsecureRemoteServer('http://localhost:3333')).toBe(false);
    expect(isInsecureRemoteServer('http://nas.local')).toBe(false);
  });

  it('normalizes server URLs and extracts clean host labels', () => {
    expect(normalizeServerInput('abs.example.com/')).toBe('https://abs.example.com');
    expect(normalizeServerInput('http://192.168.1.20:13378///')).toBe('http://192.168.1.20:13378');
    expect(extractServerHostLabel('https://abs.example.com:8443/path')).toBe(
      'abs.example.com:8443'
    );
    expect(describeCredentialStore('keyring', 'password')).toBe(
      'Linux OS Keyring · JWT Auto-Refresh'
    );
    expect(describeCredentialStore('file_fallback', 'api_key')).toBe(
      'Local 0600 Fallback · API Key'
    );
  });

  it('builds media proxy URLs safely', () => {
    expect(buildCoverUrl('http://127.0.0.1:9999/n/cover', 'li_1', true, 600)).toBe(
      'http://127.0.0.1:9999/n/cover/li_1?width=600'
    );
    expect(buildCoverUrl('http://127.0.0.1:9999/n/cover', 'li_1', false)).toBeNull();
    expect(buildAuthorImageUrl('http://127.0.0.1:9999/n/author', 'aut_1', true)).toBe(
      'http://127.0.0.1:9999/n/author/aut_1'
    );
  });

  it('maintains sorted, deduplicated bookmarks and scrub ratios', () => {
    const initial = [
      { libraryItemId: 'li_1', title: 'Later', time: 300, createdAt: 1 },
      { libraryItemId: 'li_1', title: 'Early', time: 60, createdAt: 1 },
    ];
    const added = upsertBookmarkSorted(initial, {
      libraryItemId: 'li_1',
      title: 'Middle',
      time: 180,
      createdAt: 2,
    });
    expect(added.map((b) => b.title)).toEqual(['Early', 'Middle', 'Later']);

    const renamed = upsertBookmarkSorted(added, {
      libraryItemId: 'li_1',
      title: 'Middle Renamed',
      time: 180.2,
      createdAt: 2,
    });
    expect(renamed).toHaveLength(3);
    expect(renamed[1].title).toBe('Middle Renamed');

    const afterDelete = removeBookmarkAtTime(renamed, 180);
    expect(afterDelete.map((b) => b.title)).toEqual(['Early', 'Later']);

    expect(seekTargetFromPointerRatio(0.5, 600, 1800)).toBe(1200);
    expect(seekTargetFromPointerRatio(2.0, 600, 1800)).toBe(1800);
  });

  it('clamps speed, formats speed labels, and resolves live book progress', () => {
    expect(clampPlaybackSpeed(0.1)).toBe(0.5);
    expect(clampPlaybackSpeed(4.5)).toBe(3.0);
    expect(clampPlaybackSpeed(1.2500001)).toBe(1.25);

    expect(formatSpeedLabel(1.0)).toBe('1.0×');
    expect(formatSpeedLabel(1.25)).toBe('1.25×');
    expect(formatSpeedLabel(1.5)).toBe('1.5×');

    expect(
      resolveBookLiveProgress({
        bookProgress: 0.2,
        bookCurrentTime: 200,
        bookDuration: 1000,
        isCurrentBook: false,
        liveCurrentTime: 900,
        liveDuration: 1000,
      })
    ).toEqual({ progress: 0.2, currentTime: 200 });

    expect(
      resolveBookLiveProgress({
        bookProgress: 0.2,
        bookCurrentTime: 200,
        bookDuration: 1000,
        isCurrentBook: true,
        liveCurrentTime: 500,
        liveDuration: 1000,
      })
    ).toEqual({ progress: 0.5, currentTime: 500 });
  });
});
