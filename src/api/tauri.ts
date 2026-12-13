import { invoke } from '@tauri-apps/api/core';
import { registerBackendGateway, type BackendGateway } from '../services/backendGateway';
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

export const tauriApi: BackendGateway = {
  bootstrapApp: () => invoke<BootstrapPayload>('bootstrap_app'),

  loginWithPassword: (serverUrl: string, username: string, password: string) =>
    invoke<AuthStatus>('auth_login_password', { serverUrl, username, password }),

  loginWithApiKey: (serverUrl: string, apiKey: string) =>
    invoke<AuthStatus>('auth_login_api_key', { serverUrl, apiKey }),

  logout: () => invoke<void>('auth_logout'),

  getSettings: () => invoke<AppSettings>('get_settings'),
  updateSettings: (settings: AppSettings) => invoke<AppSettings>('update_settings', { settings }),
  saveOverlayGeometry: (geometry: OverlayGeometry) =>
    invoke<void>('save_overlay_geometry', {
      x: geometry.x,
      y: geometry.y,
      width: geometry.width,
      height: geometry.height,
    }),
  resetOverlayGeometry: () => invoke<AppSettings>('reset_overlay_geometry'),

  getLibraries: () => invoke<LibrarySummary[]>('abs_get_libraries'),
  getHomeShelves: (libraryId: string) =>
    invoke<HomeShelvesResponse>('abs_get_home_shelves', { libraryId }),
  getLibraryItems: (libraryId: string, query: LibraryItemsQuery) =>
    invoke<LibraryItemsResponse>('abs_get_library_items', { libraryId, query }),
  getLibraryFilters: (libraryId: string) =>
    invoke<LibraryFilterData>('abs_get_library_filters', { libraryId }),
  getSeries: (libraryId: string) => invoke<SeriesSummary[]>('abs_get_series', { libraryId }),
  getAuthors: (libraryId: string) => invoke<AuthorSummary[]>('abs_get_authors', { libraryId }),
  getAuthorDetail: (authorId: string) =>
    invoke<AuthorDetail>('abs_get_author_detail', { authorId }),
  getItemDetail: (itemId: string) => invoke<BookDetail>('abs_get_item_detail', { itemId }),

  createBookmark: (itemId: string, time: number, title: string) =>
    invoke<AbsBookmark>('abs_create_bookmark', { itemId, time, title }),
  updateBookmark: (itemId: string, time: number, title: string) =>
    invoke<AbsBookmark>('abs_update_bookmark', { itemId, time, title }),
  deleteBookmark: (itemId: string, time: number) =>
    invoke<void>('abs_delete_bookmark', { itemId, time }),
  setItemFinished: (itemId: string, isFinished: boolean, currentTime: number, duration: number) =>
    invoke<void>('abs_set_item_finished', {
      itemId,
      isFinished,
      currentTime,
      duration,
    }),

  getDownloadedIds: () => invoke<string[]>('downloads_get_ids'),
  listDownloads: (libraryId?: string) =>
    invoke<DownloadedBookInfo[]>('downloads_list', { libraryId: libraryId ?? null }),
  startDownload: (itemId: string) => invoke<DownloadedBookInfo>('downloads_start', { itemId }),
  removeDownload: (itemId: string) => invoke<void>('downloads_remove', { itemId }),

  getPlaybackSnapshot: () => invoke<PlaybackSnapshot>('player_get_snapshot'),
  playItem: (itemId: string, startTime?: number) =>
    invoke<PlaybackSnapshot>('player_play_item', {
      itemId,
      startTime: startTime ?? null,
    }),
  togglePlayPause: () => invoke<void>('player_toggle_play_pause'),
  play: () => invoke<void>('player_play'),
  pause: () => invoke<void>('player_pause'),
  prepareForRelaunch: () => invoke<void>('player_prepare_for_relaunch'),
  seek: (positionSec: number) => invoke<void>('player_seek', { positionSec }),
  skip: (deltaSec: number) => invoke<void>('player_skip', { deltaSec }),
  skipBackward: () => invoke<void>('player_skip_backward'),
  skipForward: () => invoke<void>('player_skip_forward'),
  nextChapter: () => invoke<void>('player_next_chapter'),
  prevChapter: () => invoke<void>('player_prev_chapter'),
  jumpToChapter: (chapterIndex: number) => invoke<void>('player_jump_to_chapter', { chapterIndex }),
  setSpeed: (speed: number) => invoke<void>('player_set_speed', { speed }),
  setVolume: (volume: number) => invoke<void>('player_set_volume', { volume }),
  setMuted: (muted: boolean) => invoke<void>('player_set_muted', { muted }),
  setSleepTimer: (spec: SleepTimerSpec) => invoke<void>('player_set_sleep_timer', { spec }),

  showOverlay: (geometry?: Partial<OverlayGeometry>) =>
    invoke<void>('show_overlay', {
      x: geometry?.x ?? null,
      y: geometry?.y ?? null,
      width: geometry?.width ?? null,
      height: geometry?.height ?? null,
    }),
  hideOverlay: () => invoke<void>('hide_overlay'),
  toggleOverlay: () => invoke<boolean>('toggle_overlay'),
  isOverlayVisible: () => invoke<boolean>('is_overlay_visible'),
  getOverlayGeometry: () => invoke<OverlayGeometry | null>('get_overlay_geometry'),
  refreshOverlayTopmost: () => invoke<void>('refresh_overlay_topmost'),
  getLinuxDisplayServer: () => invoke<string | null>('get_linux_display_server'),
  focusMainWindow: () => invoke<void>('focus_main_window'),
  setOverlayGhostMode: (enabled: boolean) => invoke<boolean>('set_overlay_ghost_mode', { enabled }),
  toggleOverlayGhostMode: () => invoke<boolean>('toggle_overlay_ghost_mode'),
};

registerBackendGateway(tauriApi);
