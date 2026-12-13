import type { StateCreator } from 'zustand';
import type {
  AppSettings,
  AuthorSummary,
  AuthStatus,
  BookSummary,
  DownloadProgressPayload,
  HomeShelvesResponse,
  LibraryFilterData,
  LibraryItemsQuery,
  LibrarySummary,
  PlaybackSnapshot,
  PlaybackTickPayload,
  SeriesSummary,
  ThemeMode,
} from '../../types/abs';

export type ActiveNavTab = 'home' | 'library' | 'series' | 'authors' | 'settings';

export type SubRouteView =
  | { kind: 'none' }
  | { kind: 'book'; itemId: string }
  | { kind: 'series'; series: SeriesSummary }
  | { kind: 'author'; authorId: string };

export interface AuthSlice {
  bootstrapped: boolean;
  bootstrapError: string | null;
  auth: AuthStatus | null;
  coverBaseUrl: string;
  authorImageBaseUrl: string;

  bootstrap: () => Promise<void>;
  setAuthStatus: (status: AuthStatus) => Promise<void>;
  logout: () => Promise<void>;
  coverUrlFor: (itemId: string, hasCover?: boolean, width?: number) => string | null;
  authorImageUrlFor: (authorId: string, hasImage?: boolean) => string | null;
}

export interface NavigationSlice {
  activeTab: ActiveNavTab;
  subView: SubRouteView;

  setActiveTab: (tab: ActiveNavTab) => void;
  openBookDetail: (itemId: string) => void;
  openSeriesDetail: (series: SeriesSummary) => void;
  openAuthorDetail: (authorId: string) => void;
  clearSubView: () => void;
}

export interface CatalogSlice {
  libraries: LibrarySummary[];
  activeLibraryId: string | null;

  homeShelves: HomeShelvesResponse;
  homeLoading: boolean;

  libraryItems: BookSummary[];
  libraryTotal: number;
  libraryLoading: boolean;
  libraryLoadingMore: boolean;
  libraryHasMore: boolean;
  libraryFilters: LibraryFilterData;
  libraryQuery: LibraryItemsQuery;

  seriesList: SeriesSummary[];
  seriesLoading: boolean;

  authorsList: AuthorSummary[];
  authorsLoading: boolean;

  downloadedIds: string[];
  activeDownloads: Record<string, DownloadProgressPayload>;

  selectLibrary: (libraryId: string) => Promise<void>;
  refreshHome: () => Promise<void>;
  refreshLibraryItems: (partial?: Partial<LibraryItemsQuery>) => Promise<void>;
  loadMoreLibraryItems: () => Promise<void>;
  refreshSeries: () => Promise<void>;
  refreshAuthors: () => Promise<void>;
  setDownloadedIds: (ids: string[]) => void;
  applyDownloadProgress: (progress: DownloadProgressPayload) => void;
  startBookDownload: (itemId: string) => Promise<void>;
  removeBookDownload: (itemId: string) => Promise<void>;
  resetCatalogState: () => void;
}

export interface PlaybackSlice {
  playback: PlaybackSnapshot;

  setPlaybackSnapshot: (snapshot: PlaybackSnapshot) => void;
  applyPlaybackTick: (tick: PlaybackTickPayload) => void;
  resetPlaybackState: () => void;
}

export interface SettingsSlice {
  settings: AppSettings;
  overlayVisible: boolean;

  setSettingsSnapshot: (settings: AppSettings) => void;
  setOverlayVisibleFlag: (visible: boolean) => void;
  patchSettings: (patch: Partial<AppSettings>) => Promise<void>;
  setTheme: (theme: ThemeMode) => Promise<void>;
  toggleProgressMode: () => Promise<void>;
  resetOverlayPosition: () => Promise<void>;
}

export type AppState = AuthSlice & NavigationSlice & CatalogSlice & PlaybackSlice & SettingsSlice;

export type AppSliceCreator<T> = StateCreator<AppState, [], [], T>;
