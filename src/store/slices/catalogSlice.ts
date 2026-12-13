import { getBackendGateway } from '../../services/backendGateway';
import type { BookSummary, LibraryItemsQuery } from '../../types/abs';
import { DEFAULT_LIBRARY_QUERY } from './defaults';
import type { AppSliceCreator, CatalogSlice } from './types';

function mergeDeduplicatedBooks(
  existing: readonly BookSummary[],
  incoming: readonly BookSummary[]
): BookSummary[] {
  const seen = new Set(existing.map((b) => b.id));
  const merged = [...existing];
  for (const item of incoming) {
    if (!seen.has(item.id)) {
      seen.add(item.id);
      merged.push(item);
    }
  }
  return merged;
}

export const createCatalogSlice: AppSliceCreator<CatalogSlice> = (set, get) => {
  let homeReqSeq = 0;
  let libraryReqSeq = 0;
  let seriesReqSeq = 0;
  let authorsReqSeq = 0;
  let filtersReqSeq = 0;

  return {
    libraries: [],
    activeLibraryId: null,

    homeShelves: { continueListening: [], recentlyAdded: [] },
    homeLoading: false,

    libraryItems: [],
    libraryTotal: 0,
    libraryLoading: false,
    libraryLoadingMore: false,
    libraryHasMore: false,
    libraryFilters: { genres: [], authors: [] },
    libraryQuery: DEFAULT_LIBRARY_QUERY,

    seriesList: [],
    seriesLoading: false,

    authorsList: [],
    authorsLoading: false,

    downloadedIds: [],
    activeDownloads: {},

    resetCatalogState: () => {
      homeReqSeq += 1;
      libraryReqSeq += 1;
      seriesReqSeq += 1;
      authorsReqSeq += 1;
      filtersReqSeq += 1;
      set({
        libraries: [],
        activeLibraryId: null,
        homeShelves: { continueListening: [], recentlyAdded: [] },
        homeLoading: false,
        libraryItems: [],
        libraryTotal: 0,
        libraryLoading: false,
        libraryLoadingMore: false,
        libraryHasMore: false,
        libraryFilters: { genres: [], authors: [] },
        libraryQuery: DEFAULT_LIBRARY_QUERY,
        seriesList: [],
        seriesLoading: false,
        authorsList: [],
        authorsLoading: false,
      });
    },

    selectLibrary: async (libraryId) => {
      const fSeq = ++filtersReqSeq;
      set({
        activeLibraryId: libraryId,
        subView: { kind: 'none' },
        libraryItems: [],
        libraryHasMore: false,
        seriesList: [],
        authorsList: [],
      });
      await get().patchSettings({ activeLibraryId: libraryId });

      getBackendGateway()
        .getLibraryFilters(libraryId)
        .then((filters) => {
          if (fSeq === filtersReqSeq) {
            set({ libraryFilters: filters });
          }
        })
        .catch(() => {});

      const tab = get().activeTab;
      if (tab === 'library') {
        await get().refreshLibraryItems({ page: 0 });
      } else if (tab === 'series') {
        await get().refreshSeries();
      } else if (tab === 'authors') {
        await get().refreshAuthors();
      } else {
        await get().refreshHome();
      }
    },

    refreshHome: async () => {
      const libId = get().activeLibraryId;
      if (!libId) return;
      const reqId = ++homeReqSeq;
      set({ homeLoading: true });
      try {
        const shelves = await getBackendGateway().getHomeShelves(libId);
        if (reqId === homeReqSeq) {
          set({ homeShelves: shelves, homeLoading: false });
        }
      } catch {
        if (reqId === homeReqSeq) {
          set({ homeLoading: false });
        }
      }
    },

    refreshLibraryItems: async (partial) => {
      const libId = get().activeLibraryId;
      if (!libId) return;
      const nextQuery: LibraryItemsQuery = { ...get().libraryQuery, ...partial, page: 0 };
      const reqId = ++libraryReqSeq;
      set({ libraryQuery: nextQuery, libraryLoading: true, libraryLoadingMore: false });
      try {
        const res = await getBackendGateway().getLibraryItems(libId, nextQuery);
        if (reqId === libraryReqSeq) {
          const isSingleShotSearchOrDownloaded =
            Boolean(nextQuery.search?.trim()) || nextQuery.progressFilter === 'downloaded';
          const hasMore =
            !isSingleShotSearchOrDownloaded &&
            res.results.length > 0 &&
            res.results.length < res.total;
          set({
            libraryItems: res.results,
            libraryTotal: res.total,
            libraryLoading: false,
            libraryHasMore: hasMore,
          });
        }
      } catch {
        if (reqId === libraryReqSeq) {
          set({ libraryLoading: false, libraryHasMore: false });
        }
      }
    },

    loadMoreLibraryItems: async () => {
      const state = get();
      const libId = state.activeLibraryId;
      if (!libId || state.libraryLoading || state.libraryLoadingMore || !state.libraryHasMore) {
        return;
      }

      const nextPage = state.libraryQuery.page + 1;
      const nextQuery: LibraryItemsQuery = { ...state.libraryQuery, page: nextPage };
      const reqId = libraryReqSeq;
      set({ libraryLoadingMore: true });

      try {
        const res = await getBackendGateway().getLibraryItems(libId, nextQuery);
        // Discard if a fresh search/filter/library query began while this page was in flight
        if (reqId !== libraryReqSeq) {
          return;
        }
        const merged = mergeDeduplicatedBooks(get().libraryItems, res.results);
        const hasMore = res.results.length > 0 && merged.length < res.total;
        set({
          libraryQuery: nextQuery,
          libraryItems: merged,
          libraryTotal: res.total,
          libraryLoadingMore: false,
          libraryHasMore: hasMore,
        });
      } catch {
        if (reqId === libraryReqSeq) {
          set({ libraryLoadingMore: false });
        }
      }
    },

    refreshSeries: async () => {
      const libId = get().activeLibraryId;
      if (!libId) return;
      const reqId = ++seriesReqSeq;
      set({ seriesLoading: true });
      try {
        const list = await getBackendGateway().getSeries(libId);
        if (reqId === seriesReqSeq) {
          set({ seriesList: list, seriesLoading: false });
        }
      } catch {
        if (reqId === seriesReqSeq) {
          set({ seriesLoading: false });
        }
      }
    },

    refreshAuthors: async () => {
      const libId = get().activeLibraryId;
      if (!libId) return;
      const reqId = ++authorsReqSeq;
      set({ authorsLoading: true });
      try {
        const list = await getBackendGateway().getAuthors(libId);
        if (reqId === authorsReqSeq) {
          set({ authorsList: list, authorsLoading: false });
        }
      } catch {
        if (reqId === authorsReqSeq) {
          set({ authorsLoading: false });
        }
      }
    },

    setDownloadedIds: (ids) => set({ downloadedIds: ids }),

    applyDownloadProgress: (progress) =>
      set((state) => {
        const nextActive = { ...state.activeDownloads };
        let nextIds = state.downloadedIds;

        if (progress.status === 'completed') {
          delete nextActive[progress.itemId];
          if (!nextIds.includes(progress.itemId)) {
            nextIds = [...nextIds, progress.itemId];
          }
        } else {
          nextActive[progress.itemId] = progress;
        }

        return {
          activeDownloads: nextActive,
          downloadedIds: nextIds,
        };
      }),

    startBookDownload: async (itemId) => {
      set((state) => ({
        activeDownloads: {
          ...state.activeDownloads,
          [itemId]: {
            itemId,
            status: 'downloading',
            completedTracks: 0,
            totalTracks: 0,
            downloadedBytes: 0,
            error: null,
          },
        },
      }));
      const info = await getBackendGateway().startDownload(itemId);
      set((state) => {
        const nextActive = { ...state.activeDownloads };
        delete nextActive[itemId];
        const nextIds = state.downloadedIds.includes(info.itemId)
          ? state.downloadedIds
          : [...state.downloadedIds, info.itemId];
        return {
          activeDownloads: nextActive,
          downloadedIds: nextIds,
        };
      });
    },

    removeBookDownload: async (itemId) => {
      await getBackendGateway().removeDownload(itemId);
      set((state) => {
        const nextActive = { ...state.activeDownloads };
        delete nextActive[itemId];
        return {
          activeDownloads: nextActive,
          downloadedIds: state.downloadedIds.filter((id) => id !== itemId),
        };
      });
      if (get().libraryQuery.progressFilter === 'downloaded') {
        void get().refreshLibraryItems();
      }
    },
  };
};
