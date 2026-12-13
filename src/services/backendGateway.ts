import type {
  AbsBookmark,
  AppSettings,
  AuthorDetail,
  AuthorSummary,
  AuthStatus,
  BookDetail,
  BootstrapPayload,
  DownloadedBookInfo,
  HomeShelvesResponse,
  LibraryFilterData,
  LibraryItemsQuery,
  LibraryItemsResponse,
  LibrarySummary,
  OverlayGeometry,
  PlaybackSnapshot,
  SeriesSummary,
  SleepTimerSpec,
} from '../types/abs';

/// Port interface decoupling domain/application logic from Tauri IPC transport (DIP).
export interface BackendGateway {
  bootstrapApp(): Promise<BootstrapPayload>;
  loginWithPassword(serverUrl: string, username: string, password: string): Promise<AuthStatus>;
  loginWithApiKey(serverUrl: string, apiKey: string): Promise<AuthStatus>;
  logout(): Promise<void>;

  getSettings(): Promise<AppSettings>;
  updateSettings(settings: AppSettings): Promise<AppSettings>;
  saveOverlayGeometry(geometry: OverlayGeometry): Promise<void>;
  resetOverlayGeometry(): Promise<AppSettings>;

  getLibraries(): Promise<LibrarySummary[]>;
  getHomeShelves(libraryId: string): Promise<HomeShelvesResponse>;
  getLibraryItems(libraryId: string, query: LibraryItemsQuery): Promise<LibraryItemsResponse>;
  getLibraryFilters(libraryId: string): Promise<LibraryFilterData>;
  getSeries(libraryId: string): Promise<SeriesSummary[]>;
  getAuthors(libraryId: string): Promise<AuthorSummary[]>;
  getAuthorDetail(authorId: string): Promise<AuthorDetail>;
  getItemDetail(itemId: string): Promise<BookDetail>;

  createBookmark(itemId: string, time: number, title: string): Promise<AbsBookmark>;
  updateBookmark(itemId: string, time: number, title: string): Promise<AbsBookmark>;
  deleteBookmark(itemId: string, time: number): Promise<void>;
  setItemFinished(
    itemId: string,
    isFinished: boolean,
    currentTime: number,
    duration: number
  ): Promise<void>;

  getDownloadedIds(): Promise<string[]>;
  listDownloads(libraryId?: string): Promise<DownloadedBookInfo[]>;
  startDownload(itemId: string): Promise<DownloadedBookInfo>;
  removeDownload(itemId: string): Promise<void>;

  getPlaybackSnapshot(): Promise<PlaybackSnapshot>;
  playItem(itemId: string, startTime?: number): Promise<PlaybackSnapshot>;
  togglePlayPause(): Promise<void>;
  play(): Promise<void>;
  pause(): Promise<void>;
  /** Closes the ABS session (flushing progress) and stops the player before an app restart. */
  prepareForRelaunch(): Promise<void>;
  seek(positionSec: number): Promise<void>;
  skip(deltaSec: number): Promise<void>;
  skipBackward(): Promise<void>;
  skipForward(): Promise<void>;
  nextChapter(): Promise<void>;
  prevChapter(): Promise<void>;
  jumpToChapter(chapterIndex: number): Promise<void>;
  setSpeed(speed: number): Promise<void>;
  setVolume(volume: number): Promise<void>;
  setMuted(muted: boolean): Promise<void>;
  setSleepTimer(spec: SleepTimerSpec): Promise<void>;

  showOverlay(geometry?: Partial<OverlayGeometry>): Promise<void>;
  hideOverlay(): Promise<void>;
  toggleOverlay(): Promise<boolean>;
  isOverlayVisible(): Promise<boolean>;
  getOverlayGeometry(): Promise<OverlayGeometry | null>;
  refreshOverlayTopmost(): Promise<void>;
  getLinuxDisplayServer(): Promise<string | null>;
  focusMainWindow(): Promise<void>;
  setOverlayGhostMode(enabled: boolean): Promise<boolean>;
  toggleOverlayGhostMode(): Promise<boolean>;
}

let activeGateway: BackendGateway | null = null;

export function registerBackendGateway(gateway: BackendGateway): void {
  activeGateway = gateway;
}

export function getBackendGateway(): BackendGateway {
  if (!activeGateway) {
    throw new Error('BackendGateway has not been registered');
  }
  return activeGateway;
}
