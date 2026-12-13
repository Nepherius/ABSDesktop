import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { tauriApi } from '../api/tauri';
import { registerBackendGateway, type BackendGateway } from '../services/backendGateway';
import type { BookSummary, LibraryItemsResponse } from '../types/abs';
import { createAppStore, DEFAULT_PLAYBACK, DEFAULT_SETTINGS, useAppStore } from './useAppStore';

function makeBook(id: string, title: string): BookSummary {
  return {
    id,
    libraryId: 'lib_1',
    title,
    subtitle: null,
    authorName: 'Author',
    authorId: null,
    narratorName: null,
    seriesName: null,
    seriesId: null,
    seriesSequence: null,
    genres: [],
    duration: 3600,
    currentTime: 0,
    progress: 0,
    isFinished: false,
    hasCover: true,
    addedAt: 1,
    numChapters: 10,
  };
}

describe('useAppStore & slices', () => {
  beforeEach(() => {
    registerBackendGateway(tauriApi);
    useAppStore.setState({
      settings: DEFAULT_SETTINGS,
      playback: DEFAULT_PLAYBACK,
      coverBaseUrl: 'http://127.0.0.1:45123/nonce123/cover',
      authorImageBaseUrl: 'http://127.0.0.1:45123/nonce123/author-image',
      activeTab: 'home',
      subView: { kind: 'none' },
    });
  });

  afterEach(() => {
    registerBackendGateway(tauriApi);
  });

  it('keeps settings slice pure without mutating DOM directly', () => {
    document.documentElement.setAttribute('data-theme', 'dark');
    useAppStore.getState().setSettingsSnapshot({
      ...DEFAULT_SETTINGS,
      theme: 'light',
    });
    expect(useAppStore.getState().settings.theme).toBe('light');
    // DOM attribute stays untouched until presentation useThemeSyncEffect runs
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
  });

  it('preserves chapters array identity across 4 Hz playback ticks', () => {
    const chapters = [
      { id: 0, start: 0, end: 600, title: 'Ch 1' },
      { id: 1, start: 600, end: 1200, title: 'Ch 2' },
    ];
    useAppStore.getState().setPlaybackSnapshot({
      ...DEFAULT_PLAYBACK,
      libraryItemId: 'li_1',
      status: 'playing',
      chapters,
      currentTime: 100,
    });

    const beforeChaptersRef = useAppStore.getState().playback.chapters;

    useAppStore.getState().applyPlaybackTick({
      currentTime: 100.25,
      currentChapterIndex: 0,
      currentChapterTitle: 'Ch 1',
      currentChapterStart: 0,
      currentChapterEnd: 600,
      sleepTimerMode: 'off',
      sleepTimerRemainingSec: null,
    });

    const after = useAppStore.getState().playback;
    expect(after.currentTime).toBe(100.25);
    expect(after.chapters).toBe(beforeChaptersRef);
  });

  it('discards stale out-of-order catalog responses when newer queries resolve first', async () => {
    let resolveSlow!: (res: LibraryItemsResponse) => void;
    let resolveFast!: (res: LibraryItemsResponse) => void;

    const mockGateway = {
      ...tauriApi,
      getLibraryItems: (_libId, query) => {
        if (query.search === 'slow') {
          return new Promise<LibraryItemsResponse>((resolve) => {
            resolveSlow = resolve;
          });
        }
        return new Promise<LibraryItemsResponse>((resolve) => {
          resolveFast = resolve;
        });
      },
    } satisfies BackendGateway;

    registerBackendGateway(mockGateway);
    const isolatedStore = createAppStore();
    isolatedStore.setState({ activeLibraryId: 'lib_1' });

    const pSlow = isolatedStore.getState().refreshLibraryItems({ search: 'slow' });
    const pFast = isolatedStore.getState().refreshLibraryItems({ search: 'fast' });

    resolveFast({
      results: [makeBook('b_fast', 'Fast Result')],
      total: 1,
      page: 0,
      limit: 120,
    });
    await pFast;

    // Now resolve the older slow request afterwards; it MUST be ignored
    resolveSlow({
      results: [makeBook('b_slow', 'Stale Slow Result')],
      total: 1,
      page: 0,
      limit: 120,
    });
    await pSlow;

    expect(isolatedStore.getState().libraryItems.map((b) => b.id)).toEqual(['b_fast']);
    expect(isolatedStore.getState().libraryLoading).toBe(false);
  });

  it('constructs loopback proxy URLs and manages subviews cleanly', () => {
    const cover = useAppStore.getState().coverUrlFor('li_abc', true, 400);
    expect(cover).toBe('http://127.0.0.1:45123/nonce123/cover/li_abc?width=400');
    expect(useAppStore.getState().coverUrlFor('li_abc', false)).toBeNull();

    useAppStore.getState().openBookDetail('li_dune');
    expect(useAppStore.getState().subView).toEqual({ kind: 'book', itemId: 'li_dune' });

    useAppStore.getState().clearSubView();
    expect(useAppStore.getState().subView).toEqual({ kind: 'none' });
  });

  it('appends infinite scroll pages without duplicates and tracks download progress', async () => {
    const mockGateway = {
      ...tauriApi,
      getLibraryItems: async (_libId, query) => {
        if (query.page === 0) {
          return {
            results: [makeBook('b1', 'Book 1'), makeBook('b2', 'Book 2')],
            total: 3,
            page: 0,
            limit: 2,
          };
        }
        return {
          results: [makeBook('b2', 'Book 2'), makeBook('b3', 'Book 3')],
          total: 3,
          page: 1,
          limit: 2,
        };
      },
    } satisfies BackendGateway;

    registerBackendGateway(mockGateway);
    const store = createAppStore();
    store.setState({ activeLibraryId: 'lib_1' });

    await store.getState().refreshLibraryItems({ limit: 2 });
    expect(store.getState().libraryItems.map((b) => b.id)).toEqual(['b1', 'b2']);
    expect(store.getState().libraryHasMore).toBe(true);

    await store.getState().loadMoreLibraryItems();
    expect(store.getState().libraryItems.map((b) => b.id)).toEqual(['b1', 'b2', 'b3']);
    expect(store.getState().libraryHasMore).toBe(false);

    store.getState().applyDownloadProgress({
      itemId: 'b1',
      status: 'downloading',
      completedTracks: 1,
      totalTracks: 2,
      downloadedBytes: 1024,
      error: null,
    });
    expect(store.getState().activeDownloads['b1']?.completedTracks).toBe(1);

    store.getState().applyDownloadProgress({
      itemId: 'b1',
      status: 'completed',
      completedTracks: 2,
      totalTracks: 2,
      downloadedBytes: 2048,
      error: null,
    });
    expect(store.getState().activeDownloads['b1']).toBeUndefined();
    expect(store.getState().downloadedIds).toContain('b1');
  });
});
