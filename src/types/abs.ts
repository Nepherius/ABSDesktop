export type ThemeMode = 'dark' | 'light';
export type ProgressDisplayMode = 'chapter' | 'book';
export type AuthMode = 'none' | 'password' | 'api_key';

export interface AppSettings {
  serverUrl: string;
  authMode: AuthMode;
  username: string | null;
  activeLibraryId: string | null;
  theme: ThemeMode;
  skipBackSec: number;
  skipForwardSec: number;
  smartRewindSec: number;
  progressMode: ProgressDisplayMode;
  overlayOpacity: number;
  overlayDimWhenInactive: boolean;
  overlayIdleOpacity: number;
  overlayX: number | null;
  overlayY: number | null;
  overlayWidth: number;
  overlayHeight: number;
  overlayVisible: boolean;
  overlayClickThrough: boolean;
  globalShortcutsEnabled: boolean;
  shortcutToggleOverlay: string;
  shortcutPlayPause: string;
  shortcutSkipBack: string;
  shortcutSkipForward: string;
  shortcutToggleGhost: string;
  closeToTray: boolean;
  volume: number;
  muted: boolean;
  playbackSpeed: number;
}

export interface AbsBookmark {
  libraryItemId: string | null;
  title: string;
  time: number;
  createdAt: number | null;
}

export interface AbsUser {
  id: string;
  username: string;
  type: string;
  bookmarks: AbsBookmark[];
}

export interface AuthStatus {
  authenticated: boolean;
  serverUrl: string;
  authMode: AuthMode;
  storageBackend: 'keyring' | 'file_fallback' | string;
  user: AbsUser | null;
  defaultLibraryId: string | null;
  offlineWarning: string | null;
}

export interface LibrarySummary {
  id: string;
  name: string;
  mediaType: string;
  icon: string | null;
}

export interface Chapter {
  id: number;
  start: number;
  end: number;
  title: string;
}

export interface BookSummary {
  id: string;
  libraryId: string;
  title: string;
  subtitle: string | null;
  authorName: string;
  authorId: string | null;
  narratorName: string | null;
  seriesName: string | null;
  seriesId: string | null;
  seriesSequence: string | null;
  genres: string[];
  duration: number;
  currentTime: number;
  progress: number;
  isFinished: boolean;
  hasCover: boolean;
  addedAt: number | null;
  numChapters: number;
}

export interface BookDetail {
  summary: BookSummary;
  description: string | null;
  publishedYear: string | null;
  publisher: string | null;
  chapters: Chapter[];
  bookmarks: AbsBookmark[];
  audioTracksCount: number;
}

export interface HomeShelvesResponse {
  continueListening: BookSummary[];
  recentlyAdded: BookSummary[];
}

export interface LibraryItemsQuery {
  page: number;
  limit: number;
  search?: string | null;
  sort?: 'title' | 'author' | 'addedAt' | 'duration';
  desc: boolean;
  progressFilter?: 'all' | 'in-progress' | 'not-started' | 'finished' | 'downloaded';
  genreFilter?: string | null;
}

export interface LibraryItemsResponse {
  results: BookSummary[];
  total: number;
  page: number;
  limit: number;
}

export interface AuthorFilterOption {
  id: string;
  name: string;
}

export interface LibraryFilterData {
  genres: string[];
  authors: AuthorFilterOption[];
}

export interface SeriesSummary {
  id: string;
  name: string;
  description: string | null;
  addedAt: number | null;
  totalDuration: number;
  books: BookSummary[];
}

export interface AuthorSummary {
  id: string;
  name: string;
  description: string | null;
  numBooks: number;
  hasImage: boolean;
}

export interface AuthorDetail {
  id: string;
  name: string;
  description: string | null;
  hasImage: boolean;
  books: BookSummary[];
  series: SeriesSummary[];
}

export type PlaybackStatus = 'idle' | 'loading' | 'playing' | 'paused' | 'error';

export interface PlaybackSnapshot {
  status: PlaybackStatus;
  error: string | null;
  sessionId: string | null;
  libraryItemId: string | null;
  title: string;
  authorName: string;
  seriesName: string | null;
  coverUrl: string | null;
  localArtUrl: string | null;
  currentTime: number;
  duration: number;
  chapters: Chapter[];
  currentChapterIndex: number | null;
  currentChapterTitle: string | null;
  currentChapterStart: number;
  currentChapterEnd: number;
  speed: number;
  volume: number;
  muted: boolean;
  sleepTimerMode: 'off' | 'minutes' | 'end_of_chapter';
  sleepTimerRemainingSec: number | null;
}

export interface PlaybackTickPayload {
  currentTime: number;
  currentChapterIndex: number | null;
  currentChapterTitle: string | null;
  currentChapterStart: number;
  currentChapterEnd: number;
  sleepTimerMode: 'off' | 'minutes' | 'end_of_chapter';
  sleepTimerRemainingSec: number | null;
}

export type SleepTimerSpec =
  { mode: 'off' } | { mode: 'minutes'; minutes: number } | { mode: 'end_of_chapter' };

export interface OverlayGeometry {
  x: number | null;
  y: number | null;
  width: number;
  height: number;
}

export interface DownloadProgressPayload {
  itemId: string;
  status: 'downloading' | 'completed' | 'error';
  completedTracks: number;
  totalTracks: number;
  downloadedBytes: number;
  error: string | null;
}

export interface DownloadedBookInfo {
  itemId: string;
  libraryId: string;
  summary: BookSummary;
  totalBytes: number;
  downloadedAt: number;
}

export interface BootstrapPayload {
  settings: AppSettings;
  auth: AuthStatus;
  playback: PlaybackSnapshot;
  coverBaseUrl: string;
  authorImageBaseUrl: string;
  overlayVisible: boolean;
  downloadedIds: string[];
}
